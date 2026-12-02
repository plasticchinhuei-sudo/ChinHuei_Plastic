# encoding: UTF-8
# frozen_string_literal: true

require 'sketchup.rb'
require 'extensions.rb'

module MN_Door_Extension
  PLUGIN_ID      = 'mn_door'.freeze
  PLUGIN_NAME    = 'MN_Door - Vẽ & Quản Lý Cánh Cửa CNC'.freeze
  PLUGIN_VERSION = '0.0.2'.freeze
  PLUGIN_AUTHOR  = 'Mộc Nguyên Class'.freeze

  unless file_loaded?(__FILE__)
    ext = SketchupExtension.new(PLUGIN_NAME, 'mn_door/loader')
    ext.description = 'Quản lý mẫu cánh cửa, vẽ 2D Preview (Thước, Line, Tròn, Chữ nhật, Arc) và gán layer gia công CNC.'
    ext.version     = PLUGIN_VERSION
    ext.creator     = PLUGIN_AUTHOR
    ext.copyright   = '2026, Mộc Nguyên Class'
    Sketchup.register_extension(ext, true)
    file_loaded(__FILE__)
  end
end
