# encoding: UTF-8
# frozen_string_literal: true

require 'net/http'
require 'uri'
require 'json'
require 'time'
require 'digest'
require 'fileutils'
require 'tmpdir'

module MN_Door
  module TrialGuard
    extend self

    TRIAL_DAYS = 7 unless const_defined?(:TRIAL_DAYS)
    BUILD_START_AT = Time.new(2026, 11, 20, 0, 0, 0, '+07:00').freeze unless const_defined?(:BUILD_START_AT)
    TRIAL_EXPIRES_AT = Time.new(2026, 11, 27, 23, 59, 59, '+07:00').freeze unless const_defined?(:TRIAL_EXPIRES_AT)
    BUILD_START_EPOCH = BUILD_START_AT.to_i unless const_defined?(:BUILD_START_EPOCH)
    EXPIRES_AT_EPOCH = TRIAL_EXPIRES_AT.to_i unless const_defined?(:EXPIRES_AT_EPOCH)

    REMOTE_STATUS_URL = 'https://api.mocnguyenclass.vn/mn_door/status.json'.freeze unless const_defined?(:REMOTE_STATUS_URL)
    CACHE_TTL_SEC = 300.0 unless const_defined?(:CACHE_TTL_SEC)
    CLOCK_TOLERANCE_SEC = 300 unless const_defined?(:CLOCK_TOLERANCE_SEC)
    STATE_SALT = 'MN_Door_Trial_20261120_Salt'.freeze unless const_defined?(:STATE_SALT)

    @last_remote_mono = nil
    @last_remote_res = nil
    @max_seen_epoch = 0

    def expiry_label
      Time.at(EXPIRES_AT_EPOCH).strftime('%d/%m/%Y')
    end

    def check_status(force_refresh: false)
      local_epoch = Time.now.to_i
      wm_epoch = [read_watermark_epoch, @max_seen_epoch].max

      remote = fetch_remote_status(force_refresh: force_refresh)
      net_epoch = remote[:net_epoch]

      if remote[:disabled]
        return {
          ok: false,
          reason: 'remote_disabled',
          message: remote[:message] || 'Phiên bản thử nghiệm MN_Door đã tạm ngưng hoạt động từ máy chủ.'
        }
      end

      effective_expiry = EXPIRES_AT_EPOCH
      if remote[:remote_expires_epoch] && remote[:remote_expires_epoch] < effective_expiry
        effective_expiry = remote[:remote_expires_epoch]
      end

      if net_epoch
        effective_now = net_epoch
      else
        if local_epoch < BUILD_START_EPOCH
          return {
            ok: false,
            reason: 'clock_invalid',
            message: 'Ngày giờ hệ thống không hợp lệ. Vui lòng đồng bộ đúng giờ hệ thống để sử dụng bản dùng thử MN_Door.'
          }
        end

        if wm_epoch > 0 && local_epoch < (wm_epoch - CLOCK_TOLERANCE_SEC)
          return {
            ok: false,
            reason: 'clock_rollback',
            message: 'Phát hiện đồng hồ hệ thống bị chỉnh lùi. Vui lòng đồng bộ ngày giờ chuẩn và kết nối mạng để tiếp tục.'
          }
        end

        effective_now = local_epoch
      end

      if wm_epoch > effective_expiry || effective_now > effective_expiry
        write_watermark_epoch([wm_epoch, effective_now].max)
        exp_str = Time.at(effective_expiry).strftime('%d/%m/%Y')
        return {
          ok: false,
          reason: 'expired',
          message: "Phiên bản dùng thử MN_Door (#{TRIAL_DAYS} ngày) đã hết hạn vào ngày #{exp_str}. Vui lòng liên hệ Mộc Nguyên Class để gia hạn hoặc kích hoạt bản quyền."
        }
      end

      best_epoch = [wm_epoch, effective_now].max
      @max_seen_epoch = best_epoch
      write_watermark_epoch(best_epoch)

      secs_left = [effective_expiry - effective_now, 0].max
      days_left = (secs_left / 86_400.0).ceil
      {
        ok: true,
        expires_at: effective_expiry,
        expires_label: Time.at(effective_expiry).strftime('%d/%m/%Y'),
        days_left: days_left,
        source: net_epoch ? 'network' : 'local'
      }
    rescue StandardError => e
      {
        ok: false,
        reason: 'guard_error',
        message: "Không thể xác minh thời hạn dùng thử MN_Door: #{e.message}"
      }
    end

    def active?
      check_status[:ok] == true
    end

    private

    def monotonic_now
      Process.clock_gettime(Process::CLOCK_MONOTONIC)
    rescue StandardError
      Time.now.to_f
    end

    def fetch_remote_status(force_refresh: false)
      now_mono = monotonic_now
      if !force_refresh && @last_remote_res && @last_remote_mono && (now_mono - @last_remote_mono) < CACHE_TTL_SEC
        return @last_remote_res
      end

      result = { net_epoch: nil, disabled: false, remote_expires_epoch: nil, message: nil }
      uri = URI.parse(REMOTE_STATUS_URL)
      http = Net::HTTP.new(uri.host, uri.port)
      http.use_ssl = (uri.scheme == 'https')
      http.open_timeout = 2
      http.read_timeout = 2

      req = Net::HTTP::Get.new(uri.request_uri)
      req['User-Agent'] = 'MN_Door/0.1.0 SketchUp'
      res = http.request(req)

      if res && res['date'] && !res['date'].to_s.strip.empty?
        begin
          result[:net_epoch] = Time.httpdate(res['date']).to_i
        rescue StandardError
          nil
        end
      end

      if res && res.code.to_s == '200' && res.body && !res.body.strip.empty?
        begin
          parsed = JSON.parse(res.body.dup.force_encoding('UTF-8'))
          if parsed.is_a?(Hash)
            result[:disabled] = (parsed['enabled'] == false)
            result[:message] = parsed['message'].to_s.strip unless parsed['message'].to_s.strip.empty?
            if parsed['expires_at'] && !parsed['expires_at'].to_s.strip.empty?
              result[:remote_expires_epoch] = Time.parse(parsed['expires_at'].to_s).to_i
            end
          end
        rescue StandardError
          nil
        end
      end

      @last_remote_mono = now_mono
      @last_remote_res = result
      result
    rescue StandardError
      @last_remote_mono = now_mono
      @last_remote_res = { net_epoch: nil, disabled: false, remote_expires_epoch: nil, message: nil }
    end

    def watermark_file_path
      base = if Gem.win_platform?
               ENV['LOCALAPPDATA'] || ENV['APPDATA'] || Dir.tmpdir
             else
               File.expand_path('~/Library/Application Support')
             end
      clean = MN_Door.normalize_fs_path(base)
      File.join(clean, 'MN_Door', 'trial_state.dat')
    rescue StandardError
      File.join(MN_Door.normalize_fs_path(Dir.tmpdir), 'mn_door_trial_state.dat')
    end

    def sign_epoch(epoch)
      Digest::SHA256.hexdigest("#{epoch}|#{STATE_SALT}")
    end

    def read_watermark_epoch
      path = watermark_file_path
      return 0 unless File.file?(path)

      raw = File.read(path, encoding: 'UTF-8').to_s.strip
      parts = raw.split('|', 2)
      return 0 unless parts.length == 2

      epoch = parts[0].to_i
      sig = parts[1].to_s.strip
      return 0 if epoch <= 0 || sig != sign_epoch(epoch)

      epoch
    rescue StandardError
      0
    end

    def write_watermark_epoch(epoch)
      val = epoch.to_i
      return false if val <= 0

      existing = read_watermark_epoch
      return true if existing >= val

      path = watermark_file_path
      FileUtils.mkdir_p(File.dirname(path))
      File.write(path, "#{val}|#{sign_epoch(val)}", mode: 'w:UTF-8')
      true
    rescue StandardError
      false
    end
  end
end
