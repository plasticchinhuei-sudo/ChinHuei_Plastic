# frozen_string_literal: true

require 'json'

# Modular connector for integrating any SketchUp Ruby plugin (SU 2023-2027, Ruby 2.7-3.2+)
# with MN_SQL via the local Desktop IPC Bridge (SSO) or direct Cloudflare sync inside UI::HtmlDialog.
# Completely isolated from plugin Public SSOT Settings (C:\Users\Public\MN_Class\Settings).
module MN_SQL_Connector
  CONNECTOR_DIR = File.expand_path(__dir__).freeze
  DEFAULT_HTML_PATH = File.join(CONNECTOR_DIR, 'mn_sql_panel.html').freeze
  DEFAULT_SERVER_URL = 'https://mn-sql-api.ntoan-pham.workers.dev'.freeze
  DEFAULT_BRIDGE_PORT = 47_821
  APP_ID = 'mn_sketchup_plugin'.freeze

  @dialog = nil
  @dialog_opening = false
  @ready = false
  @listeners = []

  module_function

  def normalize_path(path)
    clean = path.to_s.tr('\\', '/')
    nfc = clean.respond_to?(:unicode_normalize) ? clean.unicode_normalize(:nfc) : clean
    File.exist?(nfc) ? nfc : clean
  end

  def win_platform?
    return Gem.win_platform? if defined?(Gem) && Gem.respond_to?(:win_platform?)

    RUBY_PLATFORM =~ /mswin|mingw|cygwin/i ? true : false
  end

  def bridge_token_path
    if win_platform?
      base = ENV['LOCALAPPDATA'] || File.join(Dir.home, 'AppData', 'Local')
      normalize_path(File.join(base, 'MN_SQL', 'bridge_token'))
    else
      normalize_path(File.join(Dir.home, 'Library', 'Application Support', 'MN_SQL', 'bridge_token'))
    end
  end

  def read_bridge_token
    path = bridge_token_path
    return nil unless File.exist?(path)

    token = File.read(path, encoding: 'UTF-8').to_s.strip
    token.empty? ? nil : token
  rescue StandardError
    nil
  end

  def read_bridge_config(opts = nil)
    options = opts.is_a?(Hash) ? opts : {}
    port = (options[:bridge_port] || ENV['MN_SQL_BRIDGE_PORT'] || DEFAULT_BRIDGE_PORT).to_i
    server_url = (options[:server_url] || ENV['MN_SQL_SERVER_URL'] || DEFAULT_SERVER_URL).to_s.sub(%r{/+$}, '')
    {
      app_id: (options[:app_id] || APP_ID).to_s,
      server_url: server_url,
      bridge_url: "http://127.0.0.1:#{port}",
      bridge_token: read_bridge_token
    }
  end

  def on_event(&block)
    return nil unless block_given?

    @listeners << block
    block
  end

  def clear_listeners
    @listeners.clear
  end

  def dispatch_event(event_hash)
    @listeners.each do |cb|
      begin
        cb.call(event_hash)
      rescue StandardError => e
        warn("[MN_SQL_Connector listener error] #{e.message}")
      end
    end
  end

  def dialog_visible?
    @dialog && @dialog.respond_to?(:visible?) && @dialog.visible?
  rescue StandardError
    false
  end

  def active_model_context
    return { title: 'Standalone Ruby Test', guid: '', selection_count: 0 } unless defined?(Sketchup)

    model = Sketchup.active_model
    return { title: 'No Active Model', guid: '', selection_count: 0 } unless model

    title = model.title.to_s.strip
    title = 'Untitled.skp' if title.empty?
    guid = model.respond_to?(:guid) ? model.guid.to_s : ''
    sel_count = model.selection ? model.selection.length : 0
    {
      title: title,
      guid: guid,
      selection_count: sel_count
    }
  end

  def send_to_js(type_name, data)
    return false unless dialog_visible?

    payload = JSON.generate({ type: type_name, data: data })
    @dialog.execute_script("window.receiveFromRuby && window.receiveFromRuby(#{payload});")
    true
  rescue StandardError
    false
  end

  def push_init_config(opts = nil)
    cfg = read_bridge_config(opts)
    send_to_js('init_config', cfg)
    send_to_js('model_context', active_model_context)
  end

  def push_model_order(code, title, metadata = nil)
    return false unless dialog_visible?

    send_to_js(
      'create_order_from_ruby',
      {
        code: code.to_s,
        title: title.to_s,
        external_ref: active_model_context[:guid],
        metadata_json: metadata.is_a?(Hash) ? metadata : {}
      }
    )
  end

  def open_dialog(opts = nil)
    unless defined?(UI::HtmlDialog)
      raise 'UI::HtmlDialog is only available inside SketchUp runtime'
    end

    if dialog_visible?
      @dialog.bring_to_front
      push_init_config(opts)
      return @dialog
    end

    return @dialog if @dialog_opening

    @dialog_opening = true
    @ready = false
    options = opts.is_a?(Hash) ? opts : {}
    html_path = normalize_path(options[:html_path] || DEFAULT_HTML_PATH)

    dlg = UI::HtmlDialog.new(
      dialog_title: 'MN_SQL — Đồng Bộ Quy Trình 7 Bước',
      preferences_key: 'mn_sql_connector_dialog_v1',
      scrollable: true,
      resizable: true,
      width: 920,
      height: 680,
      style: UI::HtmlDialog::STYLE_DIALOG
    )

    dlg.set_on_closed do
      @dialog = nil
      @dialog_opening = false
      @ready = false
    end

    dlg.add_action_callback('app_ready') do |_ctx|
      @ready = true
      @dialog_opening = false
      push_init_config(options)
      dlg.bring_to_front
      dlg.execute_script('window.focus && window.focus();')
    end

    dlg.add_action_callback('mn_sql_event') do |_ctx, json_str|
      begin
        parsed = JSON.parse(json_str.to_s)
        dispatch_event(parsed)
      rescue StandardError => e
        warn("[MN_SQL_Connector invalid event JSON] #{e.message}")
      end
    end

    dlg.add_action_callback('request_model_context') do |_ctx|
      send_to_js('model_context', active_model_context)
    end

    dlg.add_action_callback('open_external_url') do |_ctx, url_str|
      url = url_str.to_s.strip
      if url.start_with?('https://') || url.start_with?('http://127.0.0.1:')
        tid = nil
        tid = UI.start_timer(0, false) do
          UI.stop_timer(tid) if tid
          UI.openURL(url)
        end
      end
    end

    @dialog = dlg
    dlg.set_file(html_path)
    dlg.show

    watchdog_tid = nil
    watchdog_tid = UI.start_timer(0.6, false) do
      UI.stop_timer(watchdog_tid) if watchdog_tid
      if !@ready && dialog_visible?
        @dialog.execute_script('window.__signalAppReady && window.__signalAppReady();')
      end
    end

    dlg
  ensure
    @dialog_opening = false unless @dialog
  end

  def register_menu
    return false unless defined?(UI) && UI.respond_to?(:menu)
    return false if @menu_registered

    @menu_registered = true
    UI.menu('Extensions').add_item('MN_SQL — Đồng bộ 7 bước') { open_dialog }
    true
  end
end
