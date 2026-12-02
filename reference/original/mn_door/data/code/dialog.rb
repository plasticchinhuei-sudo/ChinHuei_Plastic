# encoding: UTF-8
# frozen_string_literal: true

require 'sketchup.rb'
require 'json'
require 'fileutils'

module MN_Door
  module Dialog
    extend self

    PREF_KEY = 'MN_Door_DoorStudio_v1'.freeze unless const_defined?(:PREF_KEY)
    DIALOG_HTML = File.join(MN_Door::HTML_DIR, 'door_studio.html').freeze unless const_defined?(:DIALOG_HTML)

    @dialog = nil
    @dialog_opening = false
    @dialog_ready = false
    @skp_pick_busy = false
    @last_pick_mono = 0.0
    @build_busy = false
    @last_draft = nil

    def visible?
      return false if @dialog.nil?

      @dialog.respond_to?(:visible?) && @dialog.visible?
    rescue StandardError
      false
    end

    def close_dialog
      return false if @dialog.nil?

      dlg = @dialog
      @dialog = nil
      @dialog_opening = false
      @dialog_ready = false
      dlg.close if dlg.respond_to?(:visible?) && dlg.visible?
      true
    rescue StandardError
      @dialog = nil
      @dialog_opening = false
      @dialog_ready = false
      false
    end

    def public_settings_dir
      base = Gem.win_platform? ? 'C:/Users/Public/MN_Class/Settings' : File.expand_path('~/MN_Class_Shared/Settings')
      clean = MN_Door.normalize_fs_path(base)
      FileUtils.mkdir_p(clean) unless File.directory?(clean)
      clean
    rescue StandardError
      MN_Door.normalize_fs_path(Dir.tmpdir)
    end

    def templates_file_path
      File.join(public_settings_dir, 'mn_door_templates.json')
    end

    def default_templates
      [
        {
          'id' => 'tpl_comp_phang',
          'name' => 'Cánh Composite Phẳng (Khung 100)',
          'updatedAt' => '2026-11-18',
          'params' => {
            'width' => 906,
            'height' => 2150,
            'thickness' => 42,
            'frameDepth' => 100,
            'frameWidth' => 42,
            'casingWidth' => 60,
            'rebateDepth' => 15,
            'gap' => 3,
            'doorType' => 'composite_phang',
            'grainDir' => 'doc',
            'note' => 'Cửa gỗ nhựa Composite khung bao 100, nẹp chỉ 60, khuôn 42'
          },
          'variables' => [
            { 'symbol' => 'cv', 'name' => 'Trái-Phải & Trên-Dưới', 'value' => 120 },
            { 'symbol' => 'kh_k', 'name' => 'Khoét khóa', 'value' => 950 }
          ],
          'jobs' => {
            'center' => { 'layer' => 'MN_lấy dao số 1 chạy giữa tâm sâu 5mm', 'depth' => 3.0, 'tool' => 'T1' },
            'inside' => { 'layer' => 'MN_Cắt Trong D5sz', 'depth' => 42.0, 'tool' => 'T1' },
            'pocket' => { 'layer' => 'MN_PhayAm5mm', 'depth' => 6.0, 'tool' => 'T2' }
          },
          'shapes' => [
            { 'id' => 'c1_1', 'type' => 'line', 'x1' => 120, 'y1' => 120, 'x2' => 120, 'y2' => 2030, 'job' => 'center', 'formula' => 'x1=cv; y1=cv; x2=cv; y2=h-cv' },
            { 'id' => 'c1_2', 'type' => 'line', 'x1' => 786, 'y1' => 120, 'x2' => 786, 'y2' => 2030, 'job' => 'center', 'formula' => 'x1=w-cv; y1=cv; x2=w-cv; y2=h-cv' }
          ],
          'guides' => []
        },
        {
          'id' => 'tpl_comp_soi_2o',
          'name' => 'Cánh Composite Soi Chỉ 2 Ô',
          'updatedAt' => '2026-11-18',
          'params' => {
            'width' => 906,
            'height' => 2150,
            'thickness' => 42,
            'frameDepth' => 100,
            'frameWidth' => 42,
            'casingWidth' => 60,
            'rebateDepth' => 15,
            'gap' => 3,
            'doorType' => 'composite_soi_chi',
            'grainDir' => 'doc',
            'note' => 'Cửa Composite soi chỉ CNC 2 ô đối xứng'
          },
          'variables' => [
            { 'symbol' => 'cv', 'name' => 'Trái-Phải & Trên-Dưới', 'value' => 110 },
            { 'symbol' => 'k_giua', 'name' => 'Khoảng cách', 'value' => 140 }
          ],
          'jobs' => {
            'center' => { 'layer' => 'MN_lấy dao số 1 chạy giữa tâm sâu 5mm', 'depth' => 3.5, 'tool' => 'T1' },
            'inside' => { 'layer' => 'MN_Cắt Trong D5sz', 'depth' => 42.0, 'tool' => 'T1' },
            'pocket' => { 'layer' => 'MN_PhayAm5mm', 'depth' => 5.0, 'tool' => 'T2' }
          },
          'shapes' => [
            { 'id' => 'c2_1', 'type' => 'rect', 'x' => 110, 'y' => 110, 'w' => 686, 'h' => 895, 'job' => 'center', 'formula' => 'x=cv; y=cv; w=w-2*cv; h=(h-2*cv-k_giua)/2' },
            { 'id' => 'c2_2', 'type' => 'rect', 'x' => 110, 'y' => 1145, 'w' => 686, 'h' => 895, 'job' => 'center', 'formula' => 'x=cv; y=h-cv-(h-2*cv-k_giua)/2; w=w-2*cv; h=(h-2*cv-k_giua)/2' }
          ],
          'guides' => []
        },
        {
          'id' => 'tpl_comp_okinh',
          'name' => 'Cánh Composite Ô Kính Vòm',
          'updatedAt' => '2026-11-18',
          'params' => {
            'width' => 906,
            'height' => 2150,
            'thickness' => 42,
            'frameDepth' => 100,
            'frameWidth' => 42,
            'casingWidth' => 60,
            'rebateDepth' => 15,
            'gap' => 3,
            'doorType' => 'composite_okinh',
            'grainDir' => 'doc',
            'note' => 'Cửa Composite khoét ô kính vòm + chạy chỉ chân'
          },
          'variables' => [
            { 'symbol' => 'cv', 'name' => 'Cách viền kính', 'value' => 160 }
          ],
          'jobs' => {
            'center' => { 'layer' => 'MN_lấy dao số 1 chạy giữa tâm sâu 5mm', 'depth' => 3.0, 'tool' => 'T1' },
            'inside' => { 'layer' => 'MN_Cắt Trong D5sz', 'depth' => 42.0, 'tool' => 'T1' },
            'pocket' => { 'layer' => 'ABF_POCKET_Z6_HEM_KINH', 'depth' => 6.0, 'tool' => 'T2' }
          },
          'shapes' => [
            { 'id' => 'c3_1', 'type' => 'line', 'x1' => 160, 'y1' => 750, 'x2' => 746, 'y2' => 750, 'job' => 'inside' },
            { 'id' => 'c3_2', 'type' => 'line', 'x1' => 160, 'y1' => 750, 'x2' => 160, 'y2' => 1700, 'job' => 'inside' },
            { 'id' => 'c3_3', 'type' => 'line', 'x1' => 746, 'y1' => 750, 'x2' => 746, 'y2' => 1700, 'job' => 'inside' },
            { 'id' => 'c3_4', 'type' => 'arc', 'x1' => 160, 'y1' => 1700, 'x2' => 746, 'y2' => 1700, 'bulge' => 260, 'job' => 'inside' },
            { 'id' => 'c3_5', 'type' => 'rect', 'x' => 160, 'y' => 160, 'w' => 586, 'h' => 430, 'job' => 'pocket' }
          ],
          'guides' => []
        }
      ]
    end

    def load_templates
      bundled = defined?(MN_Door::Converter) ? MN_Door::Converter.load_bundled_library : []
      base_defaults = bundled.empty? ? default_templates : (default_templates + bundled)

      path = templates_file_path
      unless File.exist?(path)
        return defined?(MN_Door::Converter) ? MN_Door::Converter.enrich_library_templates(base_defaults) : base_defaults
      end

      raw = File.read(path, encoding: 'UTF-8')
      parsed = JSON.parse(raw)
      if !parsed.is_a?(Array) || parsed.empty?
        return defined?(MN_Door::Converter) ? MN_Door::Converter.enrich_library_templates(base_defaults) : base_defaults
      end

      existing_ids = parsed.map { |t| t['id'].to_s }
      missing_defaults = base_defaults.reject { |dt| existing_ids.include?(dt['id'].to_s) }
      combined = missing_defaults.empty? ? parsed : (parsed + missing_defaults)
      defined?(MN_Door::Converter) ? MN_Door::Converter.enrich_library_templates(combined) : combined
    rescue StandardError
      default_templates
    end

    def save_templates(list)
      return false unless list.is_a?(Array)

      File.write(templates_file_path, JSON.pretty_generate(list), mode: 'w:UTF-8')
      true
    rescue StandardError => e
      puts "[MN_Door] save_templates error: #{e.message}"
      false
    end

    def collect_available_layers
      layers = []
      model = Sketchup.active_model
      if model && model.respond_to?(:layers)
        model.layers.each do |layer|
          name = layer.name.to_s.strip
          next if name.empty? || name == 'Layer0' || name == 'Untagged'
          layers << name
        end
      end

      gcode_cfg = File.join(public_settings_dir, 'mn_gcode.json')
      if File.exist?(gcode_cfg)
        begin
          parsed = JSON.parse(File.read(gcode_cfg, encoding: 'UTF-8'))
          dls = parsed.dig('sub_settings', 'diagram_layer_settings.json')
          if dls.is_a?(Hash)
            dls.each_key { |k| layers << k.to_s.strip }
          end
        rescue StandardError
          nil
        end
      end

      defaults = [
        'MN_lấy dao số 1 chạy giữa tâm sâu 5mm',
        'MN_Cắt Trong D5sz',
        'MN_Cắt trong D5s12',
        'MN_PhayAm5mm',
        'ABF_POCKET_Z6_HEM_KINH',
        'ABF_PHAY_AM_Z16',
        'Cutin'
      ]
      (layers + defaults).reject(&:empty?).uniq
    rescue StandardError
      ['MN_lấy dao số 1 chạy giữa tâm sâu 5mm', 'MN_Cắt Trong D5sz', 'MN_PhayAm5mm']
    end

    def build_init_payload
      {
        'templates' => load_templates,
        'layers' => collect_available_layers,
        'draft' => @last_draft,
        'phase' => 'dialog_ready'
      }
    end

    def push_js(fn_name, payload = nil)
      return unless visible? && @dialog_ready

      js = payload.nil? ? "window.#{fn_name} && window.#{fn_name}();" : "window.#{fn_name} && window.#{fn_name}(#{JSON.generate(payload)});"
      @dialog.execute_script(js)
    rescue StandardError => e
      puts "[MN_Door] push_js error: #{e.message}"
    end

    def show_dialog
      if defined?(MN_Door::TrialGuard)
        st = MN_Door::TrialGuard.check_status
        unless st[:ok]
          close_dialog
          UI.messagebox(st[:message].to_s) if defined?(UI) && UI.respond_to?(:messagebox)
          return nil
        end
      end

      if visible?
        @dialog.bring_to_front
        push_js('mnDoorReceiveState', build_init_payload)
        return @dialog
      end
      return @dialog if @dialog_opening

      @dialog_opening = true
      @dialog_ready = false

      begin
        exp_lbl = defined?(MN_Door::TrialGuard) ? (st && st[:expires_label] ? st[:expires_label] : MN_Door::TrialGuard.expiry_label) : nil
        title_str = exp_lbl ? "MN_Door — Quản Lý & Vẽ Cánh Cửa CNC (Dùng thử đến #{exp_lbl})" : 'MN_Door — Quản Lý & Vẽ Cánh Cửa CNC'
        dlg = UI::HtmlDialog.new(
          dialog_title:    title_str,
          preferences_key: PREF_KEY,
          scrollable:      false,
          resizable:       true,
          width:           1240,
          height:          760,
          left:            80,
          top:             60,
          min_width:       960,
          min_height:      600,
          style:           UI::HtmlDialog::STYLE_DIALOG
        )

        dlg.set_on_closed do
          @dialog = nil
          @dialog_opening = false
          @dialog_ready = false
        end

        register_callbacks(dlg)
        dlg.set_file(MN_Door.normalize_fs_path(DIALOG_HTML))
        @dialog = dlg
        dlg.show
        @dialog_opening = false
        dlg
      rescue StandardError => e
        @dialog = nil
        @dialog_opening = false
        @dialog_ready = false
        puts "[MN_Door] show_dialog error: #{e.message}"
        nil
      end
    end

    def register_callbacks(dlg)
      dlg.add_action_callback('app_ready') do |_ctx|
        @dialog_ready = true
        dlg.bring_to_front if visible?
        push_js('mnDoorReceiveState', build_init_payload)
        dlg.execute_script('window.focus && window.focus();') rescue nil
      end

      dlg.add_action_callback('save_template') do |_ctx, json_str|
        begin
          tpl = JSON.parse(json_str.to_s)
          if tpl.is_a?(Hash) && !tpl['id'].to_s.empty?
            list = load_templates
            idx = list.index { |item| item['id'] == tpl['id'] }
            if idx
              list[idx] = tpl
            else
              list.unshift(tpl)
            end
            save_templates(list)
            push_js('mnDoorNotify', { 'ok' => true, 'message' => "Đã lưu mẫu \"#{tpl['name']}\"", 'templates' => list })
          end
        rescue StandardError => e
          push_js('mnDoorNotify', { 'ok' => false, 'message' => "Lỗi lưu mẫu: #{e.message}" })
        end
      end

      dlg.add_action_callback('delete_template') do |_ctx, tpl_id|
        begin
          id = tpl_id.to_s
          list = load_templates.reject { |item| item['id'].to_s == id }
          list = default_templates if list.empty?
          save_templates(list)
          push_js('mnDoorNotify', { 'ok' => true, 'message' => 'Đã xóa mẫu.', 'templates' => list })
        rescue StandardError => e
          push_js('mnDoorNotify', { 'ok' => false, 'message' => "Lỗi xóa mẫu: #{e.message}" })
        end
      end

      dlg.add_action_callback('refresh_layers') do |_ctx|
        push_js('mnDoorReceiveLayers', collect_available_layers)
      end

      dlg.add_action_callback('import_from_selection') do |_ctx|
        res = MN_Door::Converter.convert_selection
        if res['ok']
          imported = res['templates']
          user_list = File.exist?(templates_file_path) ? (JSON.parse(File.read(templates_file_path, encoding: 'UTF-8')) rescue []) : []
          user_list = [] unless user_list.is_a?(Array)
          existing_ids = user_list.map { |t| t['id'].to_s }
          imported.each do |tpl|
            user_list.unshift(tpl) unless existing_ids.include?(tpl['id'].to_s)
          end
          save_templates(user_list)
          push_js('mnDoorNotify', {
            'ok' => true,
            'message' => "Đã cover #{imported.length} cánh từ SketchUp thành mẫu.",
            'templates' => load_templates,
            'selectId' => imported.first['id']
          })
        else
          push_js('mnDoorNotify', { 'ok' => false, 'message' => res['message'] })
        end
      end

      dlg.add_action_callback('import_skp_folder') do |_ctx|
        now = Process.clock_gettime(Process::CLOCK_MONOTONIC) rescue Time.now.to_f
        next if @skp_pick_busy || (now - @last_pick_mono.to_f) < 1.0

        @skp_pick_busy = true
        @last_pick_mono = now
        tid = nil
        tid = UI.start_timer(0, false) do
          UI.stop_timer(tid) if tid
          begin
            dir = UI.select_directory(title: 'Chọn thư mục chứa file .skp cánh cửa')
            if dir && !dir.to_s.strip.empty?
              clean_dir = MN_Door.normalize_fs_path(dir)
              skp_files = Dir.glob(File.join(clean_dir, '**', '*.skp')).sort
              res = MN_Door::Converter.batch_convert_paths(skp_files, save_to_library: false)
              if res['ok'] && res['templates'].any?
                user_list = File.exist?(templates_file_path) ? (JSON.parse(File.read(templates_file_path, encoding: 'UTF-8')) rescue []) : []
                user_list = [] unless user_list.is_a?(Array)
                existing_ids = user_list.map { |t| t['id'].to_s }
                res['templates'].each { |tpl| user_list << tpl unless existing_ids.include?(tpl['id'].to_s) }
                save_templates(user_list)
                push_js('mnDoorNotify', {
                  'ok' => true,
                  'message' => "Đã cover #{res['templates'].length} mẫu từ #{res['files_scanned']} file SKP.",
                  'templates' => load_templates,
                  'selectId' => res['templates'].first['id']
                })
              else
                push_js('mnDoorNotify', { 'ok' => false, 'message' => res['message'] || 'Không tìm thấy cánh hợp lệ trong thư mục.' })
              end
            end
          rescue StandardError => e
            push_js('mnDoorNotify', { 'ok' => false, 'message' => "Lỗi quét SKP: #{e.message}" })
          ensure
            @skp_pick_busy = false
          end
        end
      end

      dlg.add_action_callback('import_cad_file') do |_ctx|
        now = Process.clock_gettime(Process::CLOCK_MONOTONIC) rescue Time.now.to_f
        next if @skp_pick_busy || (now - @last_pick_mono.to_f) < 1.0

        @skp_pick_busy = true
        @last_pick_mono = now
        tid = nil
        tid = UI.start_timer(0, false) do
          UI.stop_timer(tid) if tid
          begin
            desktop_dir = MN_Door.normalize_fs_path(File.expand_path('~/Desktop'))
            start_dir = File.directory?(desktop_dir) ? desktop_dir : public_settings_dir
            chosen = UI.openpanel('Chọn file AutoCAD (.dwg / .dxf)', start_dir, 'AutoCAD Files (*.dwg;*.dxf)|*.dwg;*.dxf||')
            if chosen && !chosen.to_s.strip.empty?
              res = MN_Door::Converter.import_cad_file(chosen, save_to_library: false)
              if res['ok'] && res['templates'].any?
                user_list = File.exist?(templates_file_path) ? (JSON.parse(File.read(templates_file_path, encoding: 'UTF-8')) rescue []) : []
                user_list = [] unless user_list.is_a?(Array)
                combined = MN_Door::Converter.enrich_library_templates(res['templates'] + user_list)
                save_templates(combined)
                push_js('mnDoorNotify', {
                  'ok' => true,
                  'message' => res['message'] || "Đã cover #{res['templates'].length} mẫu cánh từ file CAD.",
                  'templates' => load_templates,
                  'selectId' => res['templates'].first['id']
                })
              else
                push_js('mnDoorNotify', { 'ok' => false, 'message' => res['message'] || 'Không tìm thấy mẫu cánh hợp lệ trong file CAD.' })
              end
            end
          rescue StandardError => e
            push_js('mnDoorNotify', { 'ok' => false, 'message' => "Lỗi nhập CAD: #{e.message}" })
          ensure
            @skp_pick_busy = false
          end
        end
      end

      dlg.add_action_callback('apply_door_3d') do |_ctx, json_str|
        next if @build_busy

        @build_busy = true
        payload = json_str.is_a?(String) ? JSON.parse(json_str) : json_str
        tid = nil
        tid = UI.start_timer(0, false) do
          UI.stop_timer(tid) if tid
          begin
            @last_draft = payload if payload.is_a?(Hash)
            res = MN_Door::Builder.build_door(payload)
            if res.is_a?(Hash) && res['ok']
              Sketchup.status_text = res['message'].to_s
              close_dialog
            else
              push_js('mnDoorNotify', res)
            end
          ensure
            @build_busy = false
          end
        end
      rescue StandardError => e
        @build_busy = false
        push_js('mnDoorNotify', { 'ok' => false, 'message' => "Lỗi dữ liệu cánh: #{e.message}" })
      end
    end
  end
end
