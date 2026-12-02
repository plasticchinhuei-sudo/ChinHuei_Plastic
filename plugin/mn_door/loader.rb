# encoding: UTF-8
# frozen_string_literal: true

require 'sketchup.rb'

module MN_Door
  def self.normalize_fs_path(raw_path)
    clean_path = raw_path.to_s.tr('\\', '/')
    if clean_path.respond_to?(:unicode_normalize)
      nfc_path = clean_path.unicode_normalize(:nfc)
      return nfc_path if File.exist?(nfc_path)
    end
    clean_path
  rescue StandardError
    raw_path.to_s.tr('\\', '/')
  end

  ROOT_DIR = normalize_fs_path(File.dirname(__FILE__)).freeze unless const_defined?(:ROOT_DIR)
  ICON_DIR = normalize_fs_path(File.join(ROOT_DIR, 'icon')).freeze unless const_defined?(:ICON_DIR)
  DATA_DIR = normalize_fs_path(File.join(ROOT_DIR, 'data')).freeze unless const_defined?(:DATA_DIR)
  CODE_DIR = normalize_fs_path(File.join(DATA_DIR, 'code')).freeze unless const_defined?(:CODE_DIR)
  HTML_DIR = normalize_fs_path(File.join(DATA_DIR, 'html')).freeze unless const_defined?(:HTML_DIR)

  def self.require_rb(path)
    clean_path = path.to_s.sub(/\.(rb|rbe|rbx)\z/i, '')
    if defined?(Sketchup) && Sketchup.respond_to?(:require)
      Sketchup.require(clean_path)
    else
      target = %w[.rb .rbe .rbx].map { |ext| "#{clean_path}#{ext}" }.find { |f| File.file?(f) } || clean_path
      require target
    end
  end

  def self.icon_path(name)
    png = File.join(ICON_DIR, "#{name}.png")
    return png if File.exist?(png)
    svg = File.join(ICON_DIR, "#{name}.svg")
    File.exist?(svg) ? svg : nil
  end

  def self.build_ui
    return if @ui_registered
    @ui_registered = true

    cmd = UI::Command.new('Vẽ & Quản Lý Cánh Cửa') do
      MN_Door::Dialog.show_dialog
    end
    cmd.tooltip = 'MN_Door - Vẽ & Quản Lý Cánh Cửa CNC'
    cmd.status_bar_text = 'Mở hộp thoại quản lý mẫu cánh, Preview CAD 2D và gán công việc CNC.'
    if (ic = icon_path('door_manager'))
      cmd.small_icon = ic
      cmd.large_icon = ic
    end
    cmd.set_validation_proc do
      (defined?(MN_Door::Dialog) && MN_Door::Dialog.visible?) ? MF_CHECKED : MF_UNCHECKED
    rescue StandardError
      MF_UNCHECKED
    end

    begin
      menu = UI.menu('Plugins').add_submenu('MN_Door (Vẽ Cánh)')
      menu.add_item(cmd)
    rescue StandardError => e
      puts "[MN_Door] Menu init error: #{e.message}"
    end

    begin
      toolbar = UI::Toolbar.new('MN_Door')
      toolbar.add_item(cmd)
      toolbar.restore if toolbar.get_last_state != TB_HIDDEN
    rescue StandardError => e
      puts "[MN_Door] Toolbar init error: #{e.message}"
    end
  end

  require_rb(File.join(CODE_DIR, 'trial_guard'))
  require_rb(File.join(CODE_DIR, 'converter'))
  require_rb(File.join(CODE_DIR, 'builder'))
  require_rb(File.join(CODE_DIR, 'dialog'))
  build_ui
end
