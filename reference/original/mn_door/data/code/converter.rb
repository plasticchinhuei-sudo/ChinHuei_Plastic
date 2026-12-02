# encoding: UTF-8
# frozen_string_literal: true

require 'sketchup.rb'
require 'json'
require 'digest'
require 'fileutils'

module MN_Door
  module Converter
    extend self

    SCHEMA_VERSION = 1 unless const_defined?(:SCHEMA_VERSION)
    LIBRARY_FILENAME = 'door_library.json'.freeze unless const_defined?(:LIBRARY_FILENAME)

    def library_file_path
      File.join(MN_Door::DATA_DIR, 'config', LIBRARY_FILENAME)
    end

    def load_bundled_library
      path = library_file_path
      return [] unless File.exist?(path)

      raw = File.read(path, encoding: 'UTF-8')
      parsed = JSON.parse(raw)
      return parsed['templates'] if parsed.is_a?(Hash) && parsed['templates'].is_a?(Array)
      parsed.is_a?(Array) ? parsed : []
    rescue StandardError => e
      puts "[MN_Door::Converter] load_bundled_library error: #{e.message}"
      []
    end

    def save_bundled_library(templates)
      path = library_file_path
      FileUtils.mkdir_p(File.dirname(path))
      payload = {
        'schema_version' => SCHEMA_VERSION,
        'generated_at' => Time.now.strftime('%Y-%m-%d %H:%M:%S'),
        'count' => templates.length,
        'templates' => templates
      }
      File.write(path, JSON.pretty_generate(payload), mode: 'w:UTF-8')
      true
    rescue StandardError => e
      puts "[MN_Door::Converter] save_bundled_library error: #{e.message}"
      false
    end

    # Chuyển đổi Selection hiện tại trên SketchUp thành danh sách mẫu
    def convert_selection
      if defined?(MN_Door::TrialGuard)
        st = MN_Door::TrialGuard.check_status
        return { 'ok' => false, 'message' => st[:message] } unless st[:ok]
      end

      model = Sketchup.active_model
      return { 'ok' => false, 'message' => 'Không có model SketchUp đang mở.' } unless model && model.valid?

      sel = model.selection.to_a.select { |e| (e.is_a?(Sketchup::Group) || e.is_a?(Sketchup::ComponentInstance)) && e.valid? }
      return { 'ok' => false, 'message' => 'Hãy chọn ít nhất 1 Group/Component cánh cửa trong SketchUp.' } if sel.empty?

      templates = []
      sel.each_with_index do |ent, idx|
        tpl = extract_template_from_instance(ent, "SU_Selection_#{idx + 1}", 'SketchUp Selection')
        templates << tpl if tpl
      end
      return { 'ok' => false, 'message' => 'Không trích xuất được dữ liệu cánh hợp lệ từ đối tượng đang chọn.' } if templates.empty?

      { 'ok' => true, 'templates' => deduplicate_templates(templates) }
    end

    # Chuyển đổi danh sách đường dẫn SKP (dùng chung cho batch 2026/2025 và nút Quét SKP)
    def batch_convert_paths(skp_paths, save_to_library: true)
      if defined?(MN_Door::TrialGuard)
        st = MN_Door::TrialGuard.check_status
        return { 'ok' => false, 'message' => st[:message] } unless st[:ok]
      end

      model = Sketchup.active_model
      return { 'ok' => false, 'message' => 'Không có model SketchUp đang mở.' } unless model && model.valid?

      paths = Array(skp_paths).map { |p| MN_Door.normalize_fs_path(p) }.select { |p| File.exist?(p) && p.downcase.end_with?('.skp') }
      return { 'ok' => false, 'message' => 'Không tìm thấy file .skp hợp lệ.' } if paths.empty?

      raw_templates = []
      errors = []

      model.start_operation('MN_Door Batch Cover SKP', true)
      begin
        paths.each do |path|
          begin
            defn = model.definitions.load(path)
            unless defn && defn.valid?
              errors << "#{File.basename(path)}: Không tải được definition"
              next
            end
            extracted = extract_templates_from_definition(defn, path)
            raw_templates.concat(extracted)
          rescue StandardError => e
            errors << "#{File.basename(path)}: #{e.message}"
          end
        end
      ensure
        model.abort_operation
      end

      deduped = deduplicate_templates(raw_templates)
      deduped = enrich_library_templates(deduped)
      save_bundled_library(deduped) if save_to_library && !deduped.empty?

      {
        'ok' => true,
        'files_scanned' => paths.length,
        'raw_doors_found' => raw_templates.length,
        'templates' => deduped,
        'errors' => errors
      }
    end

    def extract_templates_from_definition(defn, file_path)
      base_name = File.basename(file_path, '.*')
      top_containers = defn.entities.select do |e|
        (e.is_a?(Sketchup::Group) || e.is_a?(Sketchup::ComponentInstance)) && e.valid? && !e.deleted?
      end

      results = []
      if top_containers.empty?
        tpl = extract_template_from_entities(defn.entities, Geom::Transformation.new, base_name, base_name, file_path)
        results << tpl if tpl
        return results
      end

      top_containers.each_with_index do |tg, idx|
        label = top_containers.length > 1 ? "#{base_name} ##{idx + 1}" : base_name
        tpl = extract_template_from_instance(tg, label, file_path)
        next unless tpl
        next if top_containers.length > 1 && Array(tpl['shapes']).empty?

        results << tpl
      end
      results
    end

    def extract_template_from_instance(inst, fallback_name, source_label)
      return nil unless inst && inst.valid? && !inst.deleted?

      defn = inst.respond_to?(:definition) ? inst.definition : nil
      return nil unless defn && defn.valid?

      # Tìm đệ quy nhóm [N]Cánh bên trong cụm cửa (hỗ trợ cả Component bọc thêm 1 tầng Group)
      found = find_door_leaf_with_tr(defn.entities, inst.transformation, 0)
      if found
        canh_inst, leaf_tr = found
        leaf_defn = canh_inst.definition
        outer_bb = inst.bounds
        leaf_name = clean_door_title(canh_inst.name)
        clean_fallback = clean_door_title(fallback_name)
        title = leaf_name.empty? || leaf_name.casecmp(clean_fallback).zero? ? clean_fallback : "#{clean_fallback} (#{leaf_name})"
        extract_template_from_entities(leaf_defn.entities, leaf_tr, title, clean_fallback, source_label, outer_bb: outer_bb)
      else
        extract_template_from_entities(defn.entities, inst.transformation, fallback_name, fallback_name, source_label, outer_bb: inst.bounds)
      end
    end

    def find_door_leaf_with_tr(entities, parent_tr, depth)
      return nil if depth > 4

      candidates = entities.select do |e|
        (e.is_a?(Sketchup::Group) || e.is_a?(Sketchup::ComponentInstance)) && e.valid? && !e.deleted?
      end
      return nil if candidates.empty?

      non_bounds = candidates.reject do |e|
        lname = (e.layer ? e.layer.name.to_s.downcase : '')
        ename = e.name.to_s.downcase
        lname.include?('bounds') || ename.include?('bound')
      end
      return nil if non_bounds.empty?

      named_leaf = non_bounds.find do |e|
        n = "#{e.name} #{e.definition.name}".downcase
        (n.include?('cánh') || n.include?('canh') || n.include?('door')) &&
          !e.definition.entities.grep(Sketchup::Face).empty?
      end
      return [named_leaf, parent_tr * named_leaf.transformation] if named_leaf

      # Tìm sâu hơn nếu có container lồng (như Component bọc Group1#1 bọc [3]Cánh)
      non_bounds.each do |sub|
        deeper = find_door_leaf_with_tr(sub.definition.entities, parent_tr * sub.transformation, depth + 1)
        return deeper if deeper
      end

      direct_plate = non_bounds.select { |e| !e.definition.entities.grep(Sketchup::Face).empty? }.max_by do |e|
        ents = e.definition.entities
        ents.grep(Sketchup::Face).length + ents.grep(Sketchup::Group).length * 5
      end
      direct_plate ? [direct_plate, parent_tr * direct_plate.transformation] : nil
    end

    def extract_template_from_entities(entities, world_tr, title, id_seed, source_label, outer_bb: nil)
      axes = resolve_door_axes(entities, world_tr)
      return nil unless axes

      width_mm = axes[:width_mm]
      height_mm = axes[:height_mm]
      thick_mm = axes[:thick_mm]
      return nil if width_mm < 50.0 || height_mm < 50.0

      shapes = extract_machining_shapes(entities, world_tr, axes, thick_mm)
      frame_w = 42.0
      gap = 3.0
      if outer_bb && outer_bb.valid?
        ow = project_span_mm(outer_bb, axes[:u_vec])
        frame_delta = ((ow - width_mm) / 2.0 - gap).round(1)
        frame_w = frame_delta if frame_delta >= 15.0 && frame_delta <= 120.0
      end

      jobs_cfg = build_jobs_summary_from_shapes(shapes, thick_mm)
      clean_id = 'lib_' + Digest::MD5.hexdigest("#{source_label}|#{title}|#{width_mm}|#{height_mm}")[0, 10]

      {
        'id' => clean_id,
        'name' => title,
        'source' => File.basename(source_label.to_s),
        'updatedAt' => Time.now.strftime('%Y-%m-%d'),
        'params' => {
          'width' => width_mm,
          'height' => height_mm,
          'thickness' => thick_mm,
          'frameDepth' => 100,
          'frameWidth' => frame_w,
          'casingWidth' => 60,
          'rebateDepth' => 15,
          'gap' => gap,
          'doorType' => detect_door_type(shapes),
          'grainDir' => 'doc',
          'note' => "Cover từ #{File.basename(source_label.to_s)} (#{shapes.length} nét CNC)"
        },
        'variables' => [],
        'jobs' => jobs_cfg,
        'shapes' => shapes,
        'guides' => []
      }
    end

    # Xác định mặt phẳng cánh từ pháp tuyến của Face có diện tích lớn nhất (không đoán bừa bbox)
    def resolve_door_axes(entities, world_tr)
      faces = entities.grep(Sketchup::Face).select { |f| f.valid? && !f.deleted? }
      return nil if faces.empty?

      largest_face = faces.max_by { |f| f.area.to_f }
      normal = (world_tr * largest_face.normal)
      normal = Geom::Vector3d.new(0, 1, 0) unless normal.length > 1e-6
      normal.normalize!

      # Xác định trục đứng (v_vec) ưu tiên theo Z thế giới nếu nằm gần mặt phẳng cánh
      z_world = Geom::Vector3d.new(0, 0, 1)
      if normal.dot(z_world).abs < 0.7
        v_vec = z_world - Geom::Vector3d.new(normal.x * normal.z, normal.y * normal.z, normal.z * normal.z)
        v_vec.normalize!
        u_vec = v_vec.cross(normal).normalize
        u_vec.reverse! if u_vec.x < -0.5 || (u_vec.x.abs < 0.1 && u_vec.y < -0.5)
      else
        u_vec = Geom::Vector3d.new(1, 0, 0) - Geom::Vector3d.new(normal.x * normal.x, normal.y * normal.x, normal.z * normal.x)
        u_vec = Geom::Vector3d.new(0, 1, 0) if u_vec.length < 1e-4
        u_vec.normalize!
        u_vec.reverse! if u_vec.x < -0.5
        v_vec = normal.cross(u_vec).normalize
        v_vec.reverse! if v_vec.y < -0.5
      end

      # Chiếu toàn bộ đỉnh face của cánh lên (u_vec, v_vec, normal)
      u_vals = []
      v_vals = []
      n_vals = []
      faces.each do |f|
        f.vertices.each do |vt|
          pt = world_tr * vt.position
          vec = pt - ORIGIN
          u_vals << vec.dot(u_vec).to_mm
          v_vals << vec.dot(v_vec).to_mm
          n_vals << vec.dot(normal).to_mm
        end
      end
      return nil if u_vals.empty?

      u_min, u_max = u_vals.minmax
      v_min, v_max = v_vals.minmax
      n_min, n_max = n_vals.minmax

      width_mm = (u_max - u_min).round(1)
      height_mm = (v_max - v_min).round(1)
      thick_mm = (n_max - n_min).round(1)

      # Nếu tấm nằm ngang có chiều rộng > chiều cao bất thường do xoay, chuẩn hóa vẫn giữ u_vec dương
      {
        u_vec: u_vec,
        v_vec: v_vec,
        n_vec: normal,
        u_min: u_min,
        v_min: v_min,
        width_mm: width_mm,
        height_mm: height_mm,
        thick_mm: thick_mm
      }
    end

    def project_span_mm(bb, axis_vec)
      corners = (0..7).map { |i| bb.corner(i) }
      vals = corners.map { |pt| (pt - ORIGIN).dot(axis_vec).to_mm }
      (vals.max - vals.min).round(1)
    end

    def project_pt(pt_world, axes)
      vec = pt_world - ORIGIN
      u = (vec.dot(axes[:u_vec]).to_mm - axes[:u_min]).round(1)
      v = (vec.dot(axes[:v_vec]).to_mm - axes[:v_min]).round(1)
      [u, v]
    end

    def extract_machining_shapes(entities, parent_tr, axes, thick_mm)
      shapes = []
      seen_keys = {}
      seq = 0

      walk = lambda do |ents, cur_tr|
        ents.each do |ent|
          next unless (ent.is_a?(Sketchup::Group) || ent.is_a?(Sketchup::ComponentInstance)) && ent.valid? && !ent.deleted?

          sub_tr = cur_tr * ent.transformation
          defn = ent.respond_to?(:definition) ? ent.definition : nil
          next unless defn && defn.valid?

          meta = extract_cnc_meta(ent, thick_mm)
          if meta
            sub_edges = defn.entities.grep(Sketchup::Edge).select { |ed| ed.valid? && !ed.deleted? }
            if !sub_edges.empty?
              extracted = convert_edges_to_shapes(sub_edges, sub_tr, axes, meta, seen_keys, seq)
              seq += extracted.length
              shapes.concat(extracted)
              next
            end
          end

          walk.call(defn.entities, sub_tr)
        end
      end

      walk.call(entities, parent_tr)
      shapes
    end

    # Áp dụng đúng quy tắc fuji_dict/config_data của MN_Gcode (layer_paths.rb:1722-1839)
    def extract_cnc_meta(ent, thick_mm)
      layer_name = ent.layer ? ent.layer.name.to_s.strip : ''
      raw_cfg = ent.get_attribute('fuji_dict', 'config_data')
      fuji_type = ent.get_attribute('fuji_dict', 'type').to_s.strip

      if raw_cfg || !fuji_type.empty?
        cfg = begin
          raw_cfg.is_a?(Hash) ? raw_cfg : JSON.parse(raw_cfg.to_s)
        rescue StandardError
          {}
        end
        cfg = {} unless cfg.is_a?(Hash)
        return nil if cfg['is_side'] == true || cfg['side'] == true || cfg['position'].to_s.casecmp?('side')

        cfg_name = (cfg['name'] || cfg['path_name'] || ent.get_attribute('fuji_dict', 'groove_name') || fuji_type).to_s.strip
        cfg_name = 'CNC' if cfg_name.empty?
        raw_cut_type = (cfg['cut_type'] || cfg['cutType'] || cfg['groove_type'] || cfg['type_cut']).to_s.strip.downcase
        cut_type_val = case raw_cut_type
                       when '1', 'outside', 'out' then '1'
                       when '2', 'inside', 'in' then '2'
                       when '3', 'drill' then '3'
                       when '4', 'pocket' then '4'
                       when '5', 'center', 'on', 'line' then '5'
                       when '6', 'pocket_offset', 'offset' then '6'
                       else '5'
                       end

        raw_depth = (cfg['cut_depth'] || cfg['cutDepth'] || cfg['groove_depth'] || cfg['depth'])
        depth_num = parse_depth_preserving_zero(raw_depth, thick_mm)
        tool_num = (cfg['toolNumber'] || cfg['tool_number'] || cfg['tool'] || '1').to_s.strip
        tool_num = '1' if tool_num.empty?
        passes = (cfg['cut_pass'] || cfg['cutPass'] || cfg['passes'] || '1').to_s.strip
        dia_val = (cfg['diameter'] || cfg['tool_diameter']).to_s.strip
        dia_str = (!dia_val.empty? && dia_val.to_f > 0) ? "-D#{format_num_str(dia_val.to_f)}" : ''

        # Value = 0 Rule: depth == 0.0 -> giữ nguyên 0.0 và tắt job (job: nil)
        job = if !depth_num.nil? && depth_num == 0.0
                nil
              else
                case cut_type_val
                when '2', '3' then 'inside'
                when '4', '6' then 'pocket'
                when '5' then 'center'
                else nil
                end
              end

        thick_str = format_num_str(thick_mm)
        depth_str = depth_num.nil? ? '1' : format_num_str(depth_num)
        canonical_layer = "#{thick_str}_#{cfg_name.gsub(/\s+/, '-')}#{dia_str}-#{tool_num}-#{depth_str}-#{passes}-#{cut_type_val}"

        return {
          job: job,
          layer_name: canonical_layer,
          depth: depth_num.nil? ? 1.0 : depth_num,
          tool: "T#{tool_num.sub(/\AT/i, '')}",
          closed: ent.get_attribute('fuji_dict', 'closed') == true
        }
      end

      # Fallback cho layer MN_* / ABF_* chuẩn
      lname_low = layer_name.downcase
      return nil unless lname_low.start_with?('mn_', 'abf_')
      return nil if lname_low.include?('bounds') || lname_low.include?('label') || lname_low.include?('edge_banding')

      job = if lname_low =~ /tam|center|on|chi|vbit/
              'center'
            elsif lname_low =~ /trong|inside|cutin|d35|khoan/
              'inside'
            elsif lname_low =~ /phay|pocket|am|ranh|hem|huynh/
              'pocket'
            end
      return nil unless job

      { job: job, layer_name: layer_name, depth: 5.0, tool: 'T1', closed: false }
    end

    def parse_depth_preserving_zero(raw_depth, thick_mm)
      return nil if raw_depth.nil?
      txt = raw_depth.to_s.strip
      return nil if txt.empty?
      return thick_mm if txt.casecmp?('pt')
      if txt =~ /\Apt\s*\+\s*(\d+(?:[.,]\d+)?)/i
        return (thick_mm + Regexp.last_match(1).tr(',', '.').to_f).round(2)
      end

      Float(txt.tr(',', '.')).round(2)
    rescue ArgumentError, TypeError
      nil
    end

    def format_num_str(val)
      f = val.to_f
      (f == f.to_i) ? f.to_i.to_s : f.round(2).to_s
    end

    def convert_edges_to_shapes(edges, sub_tr, axes, meta, seen_keys, seq_start)
      out = []
      seq = seq_start

      # 1. Tách ArcCurve (tròn hoặc cung)
      handled_edges = {}
      edges.each do |ed|
        next if handled_edges[ed.entityID]
        curve = ed.curve
        next unless curve.is_a?(Sketchup::ArcCurve)

        curve.edges.each { |ce| handled_edges[ce.entityID] = true }
        center2d = project_pt(sub_tr * curve.center, axes)
        r_mm = (curve.radius * scale_in_plane(sub_tr, axes[:u_vec])).to_mm.round(1)
        next if r_mm < 0.5

        span = (curve.end_angle - curve.start_angle).abs
        if span >= (2.0 * Math::PI - 0.05)
          key = "C|#{meta[:layer_name]}|#{center2d[0]}|#{center2d[1]}|#{r_mm}"
          next if seen_keys[key]
          seen_keys[key] = true
          seq += 1
          out << {
            'id' => "imp_#{seq}", 'type' => 'circle',
            'cx' => center2d[0], 'cy' => center2d[1], 'r' => r_mm,
            'job' => meta[:job], 'layerName' => meta[:layer_name], 'depth' => meta[:depth], 'tool' => meta[:tool]
          }
        else
          p1 = project_pt(sub_tr * curve.first_edge.start.position, axes)
          p2 = project_pt(sub_tr * curve.last_edge.end.position, axes)
          mid_ed = curve.edges[curve.edges.length / 2]
          pm = project_pt(sub_tr * mid_ed.start.position, axes)
          bulge = calc_bulge_2d(p1, p2, pm)
          key = "A|#{meta[:layer_name]}|#{[p1, p2].sort.flatten.join('|')}|#{bulge.abs.round(1)}"
          next if seen_keys[key]
          seen_keys[key] = true
          seq += 1
          out << {
            'id' => "imp_#{seq}", 'type' => 'arc',
            'x1' => p1[0], 'y1' => p1[1], 'x2' => p2[0], 'y2' => p2[1], 'bulge' => bulge,
            'job' => meta[:job], 'layerName' => meta[:layer_name], 'depth' => meta[:depth], 'tool' => meta[:tool]
          }
        end
      end

      # 2. Nhóm đoạn thẳng thành hình chữ nhật khép kín nếu đúng 4 cạnh vuông góc, còn lại thành line
      rem_segs = []
      edges.each do |ed|
        next if handled_edges[ed.entityID]
        p1 = project_pt(sub_tr * ed.start.position, axes)
        p2 = project_pt(sub_tr * ed.end.position, axes)
        next if Math.hypot(p2[0] - p1[0], p2[1] - p1[1]) < 0.2
        rem_segs << [p1, p2]
      end

      if rem_segs.length == 4 && axis_aligned_rect?(rem_segs)
        xs = rem_segs.flatten.each_slice(2).map { |pt| pt[0] }
        ys = rem_segs.flatten.each_slice(2).map { |pt| pt[1] }
        rx = xs.min.round(1)
        ry = ys.min.round(1)
        rw = (xs.max - xs.min).round(1)
        rh = (ys.max - ys.min).round(1)
        key = "R|#{meta[:layer_name]}|#{rx}|#{ry}|#{rw}|#{rh}"
        unless seen_keys[key]
          seen_keys[key] = true
          seq += 1
          out << {
            'id' => "imp_#{seq}", 'type' => 'rect',
            'x' => rx, 'y' => ry, 'w' => rw, 'h' => rh,
            'job' => meta[:job], 'layerName' => meta[:layer_name], 'depth' => meta[:depth], 'tool' => meta[:tool]
          }
        end
        return out
      end

      rem_segs.each do |p1, p2|
        ordered = [p1, p2].sort
        key = "L|#{meta[:layer_name]}|#{ordered[0][0]}|#{ordered[0][1]}|#{ordered[1][0]}|#{ordered[1][1]}"
        next if seen_keys[key]
        seen_keys[key] = true
        seq += 1
        out << {
          'id' => "imp_#{seq}", 'type' => 'line',
          'x1' => p1[0], 'y1' => p1[1], 'x2' => p2[0], 'y2' => p2[1],
          'job' => meta[:job], 'layerName' => meta[:layer_name], 'depth' => meta[:depth], 'tool' => meta[:tool]
        }
      end
      out
    end

    def axis_aligned_rect?(segs)
      pts = []
      segs.each do |p1, p2|
        dx = (p2[0] - p1[0]).abs
        dy = (p2[1] - p1[1]).abs
        return false unless dx < 0.3 || dy < 0.3
        pts << p1 << p2
      end
      xs = pts.map { |p| p[0] }.uniq { |v| v.round(0) }
      ys = pts.map { |p| p[1] }.uniq { |v| v.round(0) }
      xs.length == 2 && ys.length == 2
    end

    def scale_in_plane(tr, vec)
      v = tr * vec
      len = v.length
      len > 1e-6 ? len : 1.0
    end

    def calc_bulge_2d(p1, p2, pm)
      dx = p2[0] - p1[0]
      dy = p2[1] - p1[1]
      len = Math.hypot(dx, dy)
      return 0.0 if len < 0.01

      mx = (p1[0] + p2[0]) / 2.0
      my = (p1[1] + p2[1]) / 2.0
      (((pm[0] - mx) * (-dy / len)) + ((pm[1] - my) * (dx / len))).round(1)
    end

    def build_jobs_summary_from_shapes(shapes, thick_mm)
      jobs = {
        'center' => { 'layer' => 'MN_lấy dao số 1 chạy giữa tâm sâu 5mm', 'depth' => 3.0, 'tool' => 'T1' },
        'inside' => { 'layer' => 'MN_Cắt Trong D5sz', 'depth' => thick_mm, 'tool' => 'T1' },
        'pocket' => { 'layer' => 'MN_PhayAm5mm', 'depth' => 5.0, 'tool' => 'T2' }
      }
      %w[center inside pocket].each do |jk|
        match = shapes.find { |s| s['job'] == jk && !s['layerName'].to_s.empty? }
        next unless match

        jobs[jk] = {
          'layer' => match['layerName'],
          'depth' => match['depth'].nil? ? jobs[jk]['depth'] : match['depth'],
          'tool' => match['tool'] || jobs[jk]['tool']
        }
      end
      jobs
    end

    def detect_door_type(shapes)
      has_inside = shapes.any? { |s| s['job'] == 'inside' }
      has_pocket = shapes.any? { |s| s['job'] == 'pocket' }
      return 'composite_okinh' if has_inside
      return 'composite_soi_chi' if has_pocket || !shapes.empty?

      'composite_phang'
    end

    def clean_door_title(raw_name)
      cleaned = raw_name.to_s.strip
      cleaned = cleaned.sub(/\s*\(\[\d+\]\s*(?:Cánh|Canh|DOOR)\)\s*$/i, '')
      cleaned = cleaned.sub(/\s*\[\d+\]\s*(?:Cánh|Canh|DOOR)\s*$/i, '')
      cleaned.strip
    end

    def canonical_shape_entry(shape, w, mirror)
      return nil unless shape.is_a?(Hash)

      st = shape['type'].to_s
      job = shape['job'].to_s
      case st
      when 'line', 'arc'
        x1 = mirror ? (w - shape['x1'].to_f) : shape['x1'].to_f
        y1 = shape['y1'].to_f
        x2 = mirror ? (w - shape['x2'].to_f) : shape['x2'].to_f
        y2 = shape['y2'].to_f
        bulge = shape['bulge'].to_f
        bulge = -bulge if mirror
        p1 = [x1.round(0), y1.round(0)]
        p2 = [x2.round(0), y2.round(0)]
        if (p2 <=> p1) < 0
          p1, p2 = p2, p1
          bulge = -bulge
        end
        [st, job, p1, p2, bulge.round(1)]
      when 'rect'
        rx = mirror ? (w - shape['x'].to_f - shape['w'].to_f) : shape['x'].to_f
        [st, job, rx.round(0), shape['y'].to_f.round(0), shape['w'].to_f.round(0), shape['h'].to_f.round(0)]
      when 'circle'
        cx = mirror ? (w - shape['cx'].to_f) : shape['cx'].to_f
        [st, job, cx.round(0), shape['cy'].to_f.round(0), shape['r'].to_f.round(0)]
      when 'point'
        px = mirror ? (w - shape['x'].to_f) : shape['x'].to_f
        [st, job, px.round(0), shape['y'].to_f.round(0)]
      else
        [st, job, shape.to_s]
      end
    end

    def dedupe_shapes_list(shapes, w = 0.0)
      seen = {}
      result = []
      Array(shapes).each do |s|
        sig = canonical_shape_entry(s, w, false)
        next unless sig
        next if seen[sig]

        seen[sig] = true
        result << s
      end
      result
    end

    def canonical_template_signature(tpl)
      p = tpl['params'].is_a?(Hash) ? tpl['params'] : {}
      w = p['width'].to_f
      h = p['height'].to_f
      t = p['thickness'].to_f
      shapes = Array(tpl['shapes'])

      sig_norm = shapes.map { |s| canonical_shape_entry(s, w, false) }.compact.sort_by(&:to_s)
      sig_mir = shapes.map { |s| canonical_shape_entry(s, w, true) }.compact.sort_by(&:to_s)
      canon_shapes = [sig_norm, sig_mir].min_by(&:to_s)
      Digest::MD5.hexdigest(JSON.generate([w.round(0), h.round(0), t.round(0), canon_shapes]))
    end

    def deduplicate_templates(list)
      by_sig = {}
      ordered = []
      Array(list).each do |tpl|
        next unless tpl.is_a?(Hash)

        copy = JSON.parse(JSON.generate(tpl))
        cleaned_name = clean_door_title(copy['name'])
        copy['name'] = cleaned_name unless cleaned_name.empty?
        p = copy['params'].is_a?(Hash) ? copy['params'] : {}
        copy['shapes'] = dedupe_shapes_list(copy['shapes'], p['width'].to_f)
        sig = canonical_template_signature(copy)
        if by_sig[sig]
          by_sig[sig]['_dup_count'] += 1
        else
          copy['_dup_count'] = 1
          by_sig[sig] = copy
          ordered << copy
        end
      end
      ordered.each do |tpl|
        cnt = tpl.delete('_dup_count').to_i
        p = tpl['params'].is_a?(Hash) ? tpl['params'] : {}
        note_str = p['note'].to_s
        if cnt > 1 && !note_str.include?('giống nhau')
          p['note'] = note_str.empty? ? "×#{cnt} cánh giống nhau" : "#{note_str} · ×#{cnt} cánh giống nhau"
        end
      end
      ordered
    end

    def clean_and_dedupe_bundled_library!
      list = load_bundled_library
      return 0 if list.empty?

      cleaned = enrich_library_templates(list)
      save_bundled_library(cleaned)
      cleaned.length
    end

    # Tham số hóa không phá hủy cho danh sách mẫu thư viện (trả về bản sao mới)
    def enrich_library_templates(list)
      seen_sig = {}
      out = []
      Array(list).each do |tpl|
        next unless tpl.is_a?(Hash)

        copy = JSON.parse(JSON.generate(tpl))
        cleaned_name = clean_door_title(copy['name'])
        copy['name'] = cleaned_name unless cleaned_name.empty?
        p = copy['params'].is_a?(Hash) ? copy['params'] : {}
        copy['shapes'] = dedupe_shapes_list(copy['shapes'], p['width'].to_f)
        sig = canonical_template_signature(copy)
        next if seen_sig[sig]

        seen_sig[sig] = true
        has_vars = copy['variables'].is_a?(Array) && !copy['variables'].empty?
        has_formulas = Array(copy['shapes']).any? { |s| s.is_a?(Hash) && !s['formula'].to_s.strip.empty? }
        out << ((has_vars && has_formulas) ? copy : parametrize_template!(copy))
      end
      out
    rescue StandardError
      Array(list)
    end

    ROLE_META = {
      tp: { sym: 'tp', name: 'Trái-Phải' },
      td: { sym: 'td', name: 'Trên-Dưới' },
      ct: { sym: 'ct', name: 'Cách trái' },
      cp: { sym: 'cp', name: 'Cách phải' },
      cd: { sym: 'cd', name: 'Cách dưới' },
      cn: { sym: 'cn', name: 'Cách trên' },
      rw: { sym: 'rw', name: 'Rộng ô' },
      rh: { sym: 'rh', name: 'Cao ô' },
      bk: { sym: 'bk', name: 'Bán kính' },
      vg: { sym: 'vg', name: 'Độ võng' }
    }.freeze unless const_defined?(:ROLE_META)

    # Tự động sinh biến kiểu OneClick Props (Trái-Phải, Trên-Dưới, Cách dưới...) và công thức neo w/h
    def parametrize_template!(tpl)
      return tpl unless tpl.is_a?(Hash)

      p = tpl['params'] || {}
      w = p['width'].to_f
      h = p['height'].to_f
      shapes = Array(tpl['shapes'])
      return tpl if w <= 1.0 || h <= 1.0 || shapes.empty?

      # Quét trước các cặp tọa độ đối xứng theo X và Y để gom thành Trái-Phải / Trên-Dưới
      x_vals = []
      y_vals = []
      shapes.each do |s|
        next unless s.is_a?(Hash)
        case s['type']
        when 'rect'
          x_vals << s['x'].to_f << (s['x'].to_f + s['w'].to_f)
          y_vals << s['y'].to_f << (s['y'].to_f + s['h'].to_f)
        when 'line', 'arc'
          x_vals << s['x1'].to_f << s['x2'].to_f
          y_vals << s['y1'].to_f << s['y2'].to_f
        when 'circle'
          x_vals << s['cx'].to_f
          y_vals << s['cy'].to_f
        when 'point'
          x_vals << s['x'].to_f
          y_vals << s['y'].to_f
        end
      end

      sym_x = {}
      x_vals.each do |xv|
        next if xv <= 0.5 || xv >= w * 0.5
        mirror = w - xv
        sym_x[xv.round(1)] = true if x_vals.any? { |other| (other - mirror).abs <= 0.15 }
      end

      sym_y = {}
      y_vals.each do |yv|
        next if yv <= 0.5 || yv >= h * 0.5
        mirror = h - yv
        sym_y[yv.round(1)] = true if y_vals.any? { |other| (other - mirror).abs <= 0.15 }
      end

      variables = []
      var_index = {}
      name_counts = Hash.new(0)

      describe_shape_context = lambda do |s|
        lname = s['layerName'].to_s
        raw_tag = ''
        if lname =~ /\A\d+(?:\.\d+)?_([^-]+)-/
          raw_tag = Regexp.last_match(1).to_s.downcase
        elsif !lname.empty?
          raw_tag = lname.downcase
        end

        tag = if raw_tag.include?('phayam') || raw_tag.include?('phay_am')
                'Phay âm'
              elsif raw_tag.include?('baoam') || raw_tag.include?('bao_am')
                'Bao âm'
              elsif raw_tag.include?('huynh')
                'Huỳnh'
              elsif raw_tag.include?('vbit')
                num_m = raw_tag.match(/vbit(\d+)/)
                num_m ? "Chỉ V#{num_m[1]}" : 'Chỉ V-bit'
              elsif raw_tag.include?('dao')
                num_m = raw_tag.match(/dao(\d+)/)
                num_m ? "Chỉ D#{num_m[1]}" : 'Chỉ'
              else
                case s['job']
                when 'inside' then 'Cắt trong'
                when 'pocket' then 'Phay nền'
                when 'center' then 'Chỉ tâm'
                else 'Nét'
                end
              end

        case s['type']
        when 'rect'
          rw_v = s['w'].to_f
          rh_v = s['h'].to_f
          if rw_v > w * 0.35 && rh_v > h * 0.35
            "Khung #{tag}"
          elsif rw_v <= 80.0 && rh_v <= 260.0
            "Ô #{tag}"
          else
            "Hộp #{tag}"
          end
        when 'line'
          dx = (s['x2'].to_f - s['x1'].to_f).abs
          dy = (s['y2'].to_f - s['y1'].to_f).abs
          if dx <= 0.5
            "#{tag} dọc"
          elsif dy <= 0.5
            "#{tag} ngang"
          else
            "#{tag} xiên"
          end
        when 'circle'
          "Tròn #{tag}"
        when 'arc'
          "Vòm #{tag}"
        when 'point'
          "Điểm #{tag}"
        else
          tag
        end
      end

      role_counters = Hash.new(0)
      alloc_var = lambda do |role, raw_val, ctx_label|
        val = raw_val.to_f.round(1)
        key = [role, val]
        return var_index[key] if var_index[key]

        meta = ROLE_META[role]
        role_counters[role] += 1
        n = role_counters[role]
        sym = n == 1 ? meta[:sym] : "#{meta[:sym]}#{n}"
        base_label = "#{ctx_label} · #{meta[:name]}"
        name_counts[base_label] += 1
        c = name_counts[base_label]
        label = c == 1 ? base_label : "#{base_label} #{c}"
        variables << { 'symbol' => sym, 'name' => label, 'value' => val }
        var_index[key] = sym
        sym
      end

      anchor_x = lambda do |px, ctx_label|
        if px.abs <= 0.1
          '0'
        elsif (px - w).abs <= 0.1
          'w'
        elsif (px - w * 0.5).abs <= 0.1
          'w/2'
        elsif px <= w * 0.5
          role = sym_x[px.round(1)] ? :tp : :ct
          alloc_var.call(role, px, ctx_label)
        else
          mr = (w - px).round(1)
          role = sym_x[mr] ? :tp : :cp
          "w-#{alloc_var.call(role, mr, ctx_label)}"
        end
      end

      anchor_y = lambda do |py, ctx_label|
        if py.abs <= 0.1
          '0'
        elsif (py - h).abs <= 0.1
          'h'
        elsif (py - h * 0.5).abs <= 0.1
          'h/2'
        elsif py <= h * 0.5
          role = sym_y[py.round(1)] ? :td : :cd
          alloc_var.call(role, py, ctx_label)
        else
          mt = (h - py).round(1)
          role = sym_y[mt] ? :td : :cn
          "h-#{alloc_var.call(role, mt, ctx_label)}"
        end
      end

      shapes.each do |s|
        next unless s.is_a?(Hash)
        ctx_label = describe_shape_context.call(s)
        case s['type']
        when 'rect'
          rx = s['x'].to_f
          ry = s['y'].to_f
          rw = s['w'].to_f
          rh = s['h'].to_f
          m_l = rx.round(1)
          m_r = (w - (rx + rw)).round(1)
          m_b = ry.round(1)
          m_t = (h - (ry + rh)).round(1)

          if m_l.abs <= 0.15 && m_r.abs <= 0.15
            xe = '0'
            we = 'w'
          elsif (m_l - m_r).abs <= 0.15 && m_l > 0.5
            vx = alloc_var.call(:tp, m_l, ctx_label)
            xe = vx
            we = "w-2*#{vx}"
          elsif m_l >= 0.0 && m_r >= 0.0 && rx <= w * 0.5 && (rx + rw) >= w * 0.5
            vl = m_l.abs <= 0.15 ? '0' : alloc_var.call(sym_x[m_l] ? :tp : :ct, m_l, ctx_label)
            vr = m_r.abs <= 0.15 ? '0' : alloc_var.call(sym_x[m_r] ? :tp : :cp, m_r, ctx_label)
            xe = vl
            we = "w-#{vl}-#{vr}"
          elsif rx <= w * 0.5
            vl = m_l.abs <= 0.15 ? '0' : alloc_var.call(sym_x[m_l] ? :tp : :ct, m_l, ctx_label)
            vw = alloc_var.call(:rw, rw, ctx_label)
            xe = vl
            we = vw
          else
            vr = m_r.abs <= 0.15 ? '0' : alloc_var.call(sym_x[m_r] ? :tp : :cp, m_r, ctx_label)
            vw = alloc_var.call(:rw, rw, ctx_label)
            xe = "w-#{vr}-#{vw}"
            we = vw
          end

          if m_b.abs <= 0.15 && m_t.abs <= 0.15
            ye = '0'
            he = 'h'
          elsif (m_b - m_t).abs <= 0.15 && m_b > 0.5
            vy = alloc_var.call(:td, m_b, ctx_label)
            ye = vy
            he = "h-2*#{vy}"
          elsif m_b >= 0.0 && m_t >= 0.0 && ry <= h * 0.5 && (ry + rh) >= h * 0.5
            vb = m_b.abs <= 0.15 ? '0' : alloc_var.call(sym_y[m_b] ? :td : :cd, m_b, ctx_label)
            vt = m_t.abs <= 0.15 ? '0' : alloc_var.call(sym_y[m_t] ? :td : :cn, m_t, ctx_label)
            ye = vb
            he = "h-#{vb}-#{vt}"
          elsif ry <= h * 0.5
            vb = m_b.abs <= 0.15 ? '0' : alloc_var.call(sym_y[m_b] ? :td : :cd, m_b, ctx_label)
            vh = alloc_var.call(:rh, rh, ctx_label)
            ye = vb
            he = vh
          else
            vt = m_t.abs <= 0.15 ? '0' : alloc_var.call(sym_y[m_t] ? :td : :cn, m_t, ctx_label)
            vh = alloc_var.call(:rh, rh, ctx_label)
            ye = "h-#{vt}-#{vh}"
            he = vh
          end

          s['formula'] = "x=#{xe}; y=#{ye}; w=#{we}; h=#{he}"
        when 'line'
          s['formula'] = "x1=#{anchor_x.call(s['x1'].to_f, ctx_label)}; y1=#{anchor_y.call(s['y1'].to_f, ctx_label)}; x2=#{anchor_x.call(s['x2'].to_f, ctx_label)}; y2=#{anchor_y.call(s['y2'].to_f, ctx_label)}"
        when 'arc'
          vb = alloc_var.call(:vg, s['bulge'].to_f, ctx_label)
          s['formula'] = "x1=#{anchor_x.call(s['x1'].to_f, ctx_label)}; y1=#{anchor_y.call(s['y1'].to_f, ctx_label)}; x2=#{anchor_x.call(s['x2'].to_f, ctx_label)}; y2=#{anchor_y.call(s['y2'].to_f, ctx_label)}; bulge=#{vb}"
        when 'circle'
          vr = alloc_var.call(:bk, s['r'].to_f, ctx_label)
          s['formula'] = "cx=#{anchor_x.call(s['cx'].to_f, ctx_label)}; cy=#{anchor_y.call(s['cy'].to_f, ctx_label)}; r=#{vr}"
        when 'point'
          s['formula'] = "x=#{anchor_x.call(s['x'].to_f, ctx_label)}; y=#{anchor_y.call(s['y'].to_f, ctx_label)}"
        else
          # Giữ nguyên shape lạ (spline/bezier/...) không làm biến dạng
          nil
        end
      end

      tpl['variables'] = variables
      tpl
    end

    # =========================================================================
    # NHẬP & PHÂN TÍCH FILE AUTOCAD (.DWG / .DXF) THÀNH THƯ VIỆN CÁNH COMPOSITE
    # =========================================================================

    def import_cad_file(file_path, save_to_library: false)
      import_cad_paths([file_path], save_to_library: save_to_library)
    end

    def import_cad_paths(cad_paths, save_to_library: false)
      if defined?(MN_Door::TrialGuard)
        st = MN_Door::TrialGuard.check_status
        return { 'ok' => false, 'message' => st[:message] } unless st[:ok]
      end

      model = Sketchup.active_model
      return { 'ok' => false, 'message' => 'Không có model SketchUp đang mở.' } unless model && model.valid?

      paths = Array(cad_paths).map { |p| MN_Door.normalize_fs_path(p) }.select do |p|
        !p.empty? && File.exist?(p) && (p.downcase.end_with?('.dwg') || p.downcase.end_with?('.dxf'))
      end
      return { 'ok' => false, 'message' => 'Không tìm thấy file AutoCAD (.dwg / .dxf) hợp lệ.' } if paths.empty?

      raw_templates = []
      errors = []
      paths.each do |path|
        res = extract_templates_from_cad_file(model, path)
        if res[:templates] && !res[:templates].empty?
          raw_templates.concat(res[:templates])
        elsif res[:error]
          errors << "#{File.basename(path)}: #{res[:error]}"
        end
      end

      deduped = enrich_library_templates(deduplicate_templates(raw_templates))
      if save_to_library && !deduped.empty?
        existing = load_bundled_library
        merged = enrich_library_templates(deduped + existing)
        save_bundled_library(merged) unless merged.empty?
      end

      if deduped.empty?
        msg = errors.empty? ? 'Không phát hiện khung cánh Composite hợp lệ trong file CAD.' : errors.join(' | ')
        return { 'ok' => false, 'files_scanned' => paths.length, 'raw_doors_found' => 0, 'templates' => [], 'errors' => errors, 'message' => msg }
      end

      {
        'ok' => true,
        'files_scanned' => paths.length,
        'raw_doors_found' => raw_templates.length,
        'templates' => deduped,
        'errors' => errors,
        'message' => "Đã phân tích & cover #{deduped.length} mẫu cánh từ #{paths.length} file CAD."
      }
    end

    private

    def extract_templates_from_cad_file(model, path)
      before_ent_ids = {}
      model.entities.each { |e| before_ent_ids[e.entityID] = true }
      before_def_ids = {}
      model.definitions.each { |d| before_def_ids[d.entityID] = true }
      before_layer_names = model.layers.map(&:name)
      before_sel = model.selection.to_a.select { |e| e.valid? }
      before_tool = model.tools.active_tool_id

      raw_prims_3d = []
      begin
        ok = model.import(path, false)
        return { error: 'SketchUp không thể nạp file CAD này.' } unless ok

        model.select_tool(nil) if before_tool && model.tools.active_tool_id != before_tool
        added_ents = model.entities.reject { |e| before_ent_ids[e.entityID] }
        new_defs = model.definitions.reject { |d| before_def_ids[d.entityID] }

        if !added_ents.empty?
          flatten_cad_entities(added_ents, Geom::Transformation.new, 'Layer0', nil, raw_prims_3d)
        elsif !new_defs.empty?
          root_def = new_defs.max_by { |d| d.entities.length }
          flatten_cad_entities(root_def.entities, Geom::Transformation.new, 'Layer0', root_def.name, raw_prims_3d) if root_def
        end
      rescue StandardError => e
        return { error: e.message }
      ensure
        cleanup_cad_import_artifacts(model, before_ent_ids, before_def_ids, before_layer_names, before_sel, before_tool)
      end

      return { error: 'Không có nét 2D nào trong file CAD.' } if raw_prims_3d.empty?

      prims_2d = project_cad_prims_to_2d(raw_prims_3d)
      scale = detect_cad_scale_to_mm(prims_2d)
      scaled_prims = scale_cad_prims_2d(prims_2d, scale)
      base_name = File.basename(path, '.*')
      templates = extract_cad_door_templates(scaled_prims, base_name, path)
      { templates: templates }
    end

    def cleanup_cad_import_artifacts(model, before_ent_ids, before_def_ids, before_layer_names, before_sel, before_tool)
      model.select_tool(nil) if before_tool && model.tools.active_tool_id != before_tool
      model.start_operation('MN_Door Dọn Tạm CAD', true)
      begin
        leftover = model.entities.reject { |e| before_ent_ids[e.entityID] }
        model.entities.erase_entities(leftover) unless leftover.empty?

        2.times do
          new_defs = model.definitions.reject { |d| before_def_ids[d.entityID] }
          break if new_defs.empty?

          new_defs.reverse_each do |d|
            model.definitions.remove(d) if d.valid?
          rescue StandardError
            nil
          end
        end

        (model.layers.map(&:name) - before_layer_names).each do |ln|
          ly = model.layers[ln]
          model.layers.remove(ly, true) if ly
        rescue StandardError
          nil
        end

        model.selection.clear
        valid_sel = before_sel.select { |e| e.valid? }
        model.selection.add(*valid_sel) unless valid_sel.empty?
        model.commit_operation
      rescue StandardError
        model.abort_operation
      end
    end

    def flatten_cad_entities(entities, tr, parent_layer, block_name, out)
      local_curves = {}
      entities.each do |e|
        next unless e.valid?

        eff_layer = (e.layer && !['Layer0', 'Untagged'].include?(e.layer.name)) ? e.layer.name : parent_layer
        if e.is_a?(Sketchup::Edge)
          c = e.curve
          if c && c.is_a?(Sketchup::ArcCurve)
            next if local_curves[c.object_id]

            local_curves[c.object_id] = true
            ctr = tr * c.center
            verts = c.vertices.map { |v| tr * v.position }
            next if verts.empty?

            r = verts.first.distance(ctr).to_f
            next if r < 1e-4

            span = (c.end_angle - c.start_angle).abs
            if span >= (Math::PI * 2.0 - 0.03)
              out << { kind: :circle, p1: ctr, r: r, layer: eff_layer, blk: block_name }
            else
              p1 = verts.first
              p2 = verts.last
              pm = verts[verts.length / 2]
              out << { kind: :arc, p1: p1, p2: p2, pm: pm, ctr: ctr, r: r, layer: eff_layer, blk: block_name }
            end
          else
            out << {
              kind: :line,
              p1: tr * e.start.position,
              p2: tr * e.end.position,
              layer: eff_layer,
              blk: block_name
            }
          end
        elsif e.is_a?(Sketchup::ComponentInstance) || e.is_a?(Sketchup::Group)
          defn = e.respond_to?(:definition) ? e.definition : nil
          next unless defn && defn.valid?

          bname = defn.name.to_s
          flatten_cad_entities(defn.entities, tr * e.transformation, eff_layer, bname, out)
        end
      end
    end

    def project_cad_prims_to_2d(raw_prims_3d)
      ys = []
      zs = []
      raw_prims_3d.each do |p|
        ys << p[:p1].y.to_f
        zs << p[:p1].z.to_f
        if p[:p2]
          ys << p[:p2].y.to_f
          zs << p[:p2].z.to_f
        end
      end
      y_span = ys.empty? ? 0.0 : (ys.max - ys.min)
      z_span = zs.empty? ? 0.0 : (zs.max - zs.min)
      use_xz = (z_span > y_span * 5.0 && z_span > 1.0)

      raw_prims_3d.map do |p|
        x1 = p[:p1].x.to_f
        y1 = use_xz ? p[:p1].z.to_f : p[:p1].y.to_f
        case p[:kind]
        when :circle
          { kind: :circle, cx: x1, cy: y1, r: p[:r].to_f, layer: p[:layer], blk: p[:blk] }
        when :arc
          x2 = p[:p2].x.to_f
          y2 = use_xz ? p[:p2].z.to_f : p[:p2].y.to_f
          mx = p[:pm].x.to_f
          my = use_xz ? p[:pm].z.to_f : p[:pm].y.to_f
          cx = p[:ctr].x.to_f
          cy = use_xz ? p[:ctr].z.to_f : p[:ctr].y.to_f
          { kind: :arc, x1: x1, y1: y1, x2: x2, y2: y2, mx: mx, my: my, cx: cx, cy: cy, r: p[:r].to_f, layer: p[:layer], blk: p[:blk] }
        else
          x2 = p[:p2].x.to_f
          y2 = use_xz ? p[:p2].z.to_f : p[:p2].y.to_f
          { kind: :line, x1: x1, y1: y1, x2: x2, y2: y2, layer: p[:layer], blk: p[:blk] }
        end
      end
    end

    def cad_annotation_layer?(layer_name)
      ln = layer_name.to_s.downcase
      return true if ln =~ /defpoints|đường gióng|duong giong|\bdim\b|^dim|kich\s*thuoc|kích\s*thước|^text\b|^hatch\b|^truc\b|^axis\b/

      false
    end

    def scale_cad_prims_2d(prims_2d, factor)
      return prims_2d if (factor - 1.0).abs < 1e-6

      prims_2d.map do |p|
        case p[:kind]
        when :circle
          { kind: :circle, cx: p[:cx] * factor, cy: p[:cy] * factor, r: p[:r] * factor, layer: p[:layer], blk: p[:blk] }
        when :arc
          {
            kind: :arc,
            x1: p[:x1] * factor, y1: p[:y1] * factor,
            x2: p[:x2] * factor, y2: p[:y2] * factor,
            mx: p[:mx] * factor, my: p[:my] * factor,
            cx: p[:cx] * factor, cy: p[:cy] * factor,
            r: p[:r] * factor, layer: p[:layer], blk: p[:blk]
          }
        else
          { kind: :line, x1: p[:x1] * factor, y1: p[:y1] * factor, x2: p[:x2] * factor, y2: p[:y2] * factor, layer: p[:layer], blk: p[:blk] }
        end
      end
    end

    def cad_prim_bounds(p)
      case p[:kind]
      when :circle
        [p[:cx] - p[:r], p[:cy] - p[:r], p[:cx] + p[:r], p[:cy] + p[:r]]
      when :arc
        xs = [p[:x1], p[:x2], p[:mx]]
        ys = [p[:y1], p[:y2], p[:my]]
        [xs.min, ys.min, xs.max, ys.max]
      else
        [[p[:x1], p[:x2]].min, [p[:y1], p[:y2]].min, [p[:x1], p[:x2]].max, [p[:y1], p[:y2]].max]
      end
    end

    def detect_cad_scale_to_mm(prims_2d)
      # Kiểm tra Unitless (.to_f == mm, factor 1.0) vs Metric (.to_f * 25.4 == mm), cm (10.0), m (1000.0)
      cad_geom = prims_2d.reject { |p| cad_annotation_layer?(p[:layer]) }
      sample = cad_geom.empty? ? prims_2d : cad_geom
      best_factor = 1.0
      best_score = -1.0

      [1.0, 25.4, 10.0, 1000.0].each do |factor|
        scaled = scale_cad_prims_2d(sample, factor)
        clusters = cluster_cad_door_candidates(scaled)
        door_edges = clusters.inject(0) { |sum, c| sum + c[:prims].length }
        v_hits = 0
        h_hits = 0
        lock_r_hits = 0
        scaled.each do |p|
          if p[:kind] == :line
            dx = (p[:x2] - p[:x1]).abs
            dy = (p[:y2] - p[:y1]).abs
            v_hits += 1 if dx < 2.0 && dy.between?(1700.0, 2650.0)
            h_hits += 1 if dy < 2.0 && dx.between?(550.0, 1350.0)
          elsif p[:kind] == :circle && p[:r].between?(15.0, 36.0)
            lock_r_hits += 1
          end
        end
        score = (clusters.length * 120.0) + (door_edges * 2.0) + (v_hits * 3.0) + (h_hits * 2.0) + (lock_r_hits * 4.0)
        if score > best_score
          best_score = score
          best_factor = factor
        end
      end

      best_factor
    end

    def cluster_cad_primitives(prims_2d, pad_mm = 20.0)
      nodes = prims_2d.map do |p|
        b = cad_prim_bounds(p)
        { minx: b[0], miny: b[1], maxx: b[2], maxy: b[3], prims: [p] }
      end
      merged = true
      while merged
        merged = false
        out = []
        nodes.sort_by! { |n| [n[:minx], n[:miny]] }
        nodes.each do |n|
          hit = out.find do |r|
            !(n[:maxx] + pad_mm < r[:minx] || n[:minx] - pad_mm > r[:maxx] || n[:maxy] + pad_mm < r[:miny] || n[:miny] - pad_mm > r[:maxy])
          end
          if hit
            hit[:minx] = n[:minx] if n[:minx] < hit[:minx]
            hit[:miny] = n[:miny] if n[:miny] < hit[:miny]
            hit[:maxx] = n[:maxx] if n[:maxx] > hit[:maxx]
            hit[:maxy] = n[:maxy] if n[:maxy] > hit[:maxy]
            hit[:prims].concat(n[:prims])
            merged = true
          else
            out << n
          end
        end
        nodes = out
      end
      nodes
    end

    def cluster_cad_door_candidates(prims_mm)
      clean = prims_mm.reject do |p|
        next true if cad_annotation_layer?(p[:layer])
        next false unless p[:kind] == :line

        Math.hypot(p[:x2] - p[:x1], p[:y2] - p[:y1]) > 3500.0
      end
      clusters = cluster_cad_primitives(clean, 20.0)
      clusters.select do |c|
        cw = c[:maxx] - c[:minx]
        ch = c[:maxy] - c[:miny]
        cw.between?(450.0, 1500.0) && ch.between?(1600.0, 2800.0) && (ch / [cw, 1.0].max) >= 1.4 && c[:prims].length >= 4
      end
    end

    def extract_cad_door_templates(prims_mm, base_name, source_path)
      door_clusters = cluster_cad_door_candidates(prims_mm)
      door_clusters.sort_by! { |c| [-(c[:maxy] / 3000.0).round, c[:minx]] }

      templates = []
      door_clusters.each_with_index do |cluster, idx|
        title = door_clusters.length > 1 ? "#{base_name} ##{idx + 1}" : base_name
        tpl = build_template_from_cad_cluster(cluster, title, source_path)
        templates << tpl if tpl
      end
      templates
    end

    def build_template_from_cad_cluster(cluster, title, source_path)
      c_minx = cluster[:minx]
      c_miny = cluster[:miny]
      c_maxx = cluster[:maxx]
      c_maxy = cluster[:maxy]
      cw = c_maxx - c_minx
      ch = c_maxy - c_miny
      prims = cluster[:prims]

      lines = prims.select { |p| p[:kind] == :line }
      v_left = lines.select { |l| (l[:x2] - l[:x1]).abs < 1.5 && (l[:y2] - l[:y1]).abs >= ch * 0.72 && ((l[:x1] + l[:x2]) * 0.5) <= c_minx + 150.0 }
      v_right = lines.select { |l| (l[:x2] - l[:x1]).abs < 1.5 && (l[:y2] - l[:y1]).abs >= ch * 0.72 && ((l[:x1] + l[:x2]) * 0.5) >= c_maxx - 150.0 }
      h_bot = lines.select { |l| (l[:y2] - l[:y1]).abs < 1.5 && (l[:x2] - l[:x1]).abs >= cw * 0.65 && ((l[:y1] + l[:y2]) * 0.5) <= c_miny + 120.0 }
      h_top = lines.select { |l| (l[:y2] - l[:y1]).abs < 1.5 && (l[:x2] - l[:x1]).abs >= cw * 0.65 && ((l[:y1] + l[:y2]) * 0.5) >= c_maxy - 150.0 }

      left_xs = v_left.map { |l| ((l[:x1] + l[:x2]) * 0.5).round(1) }.uniq
      right_xs = v_right.map { |l| ((l[:x1] + l[:x2]) * 0.5).round(1) }.uniq
      bot_ys = h_bot.map { |l| ((l[:y1] + l[:y2]) * 0.5).round(1) }.uniq
      top_ys = h_top.map { |l| ((l[:y1] + l[:y2]) * 0.5).round(1) }.uniq

      left_xs << c_minx.round(1) if left_xs.empty?
      right_xs << c_maxx.round(1) if right_xs.empty?
      bot_ys << c_miny.round(1) if bot_ys.empty?
      top_ys << c_maxy.round(1) if top_ys.empty?

      inset_lefts = left_xs.select { |x| (x - c_minx) >= 18.0 && (x - c_minx) <= 115.0 }
      inset_rights = right_xs.select { |x| (c_maxx - x) >= 18.0 && (c_maxx - x) <= 115.0 }
      has_outer_frame = !inset_lefts.empty? && !inset_rights.empty?

      cand_l = has_outer_frame ? inset_lefts : left_xs
      cand_r = has_outer_frame ? inset_rights : right_xs

      best_box = [c_minx, c_miny, c_maxx, c_maxy]
      best_score = -1.0

      cand_l.each do |xl|
        cand_r.each do |xr|
          lw = xr - xl
          next unless lw.between?(450.0, 1350.0)

          bot_ys.each do |yb|
            top_ys.each do |yt|
              lh = yt - yb
              next unless lh.between?(1600.0, 2680.0)

              has_l = v_left.any? { |l| (((l[:x1] + l[:x2]) * 0.5) - xl).abs <= 1.2 && [l[:y1], l[:y2]].min <= yb + 5.0 && [l[:y1], l[:y2]].max >= yt - 5.0 }
              has_r = v_right.any? { |l| (((l[:x1] + l[:x2]) * 0.5) - xr).abs <= 1.2 && [l[:y1], l[:y2]].min <= yb + 5.0 && [l[:y1], l[:y2]].max >= yt - 5.0 }
              has_b = h_bot.any? { |l| (((l[:y1] + l[:y2]) * 0.5) - yb).abs <= 1.2 && [l[:x1], l[:x2]].min <= xl + 5.0 && [l[:x1], l[:x2]].max >= xr - 5.0 }
              has_t = h_top.any? { |l| (((l[:y1] + l[:y2]) * 0.5) - yt).abs <= 1.2 && [l[:x1], l[:x2]].min <= xl + 5.0 && [l[:x1], l[:x2]].max >= xr - 5.0 }

              exact_l = v_left.any? { |l| (((l[:x1] + l[:x2]) * 0.5) - xl).abs <= 1.0 && ([l[:y1], l[:y2]].min - yb).abs <= 1.0 && ([l[:y1], l[:y2]].max - yt).abs <= 1.0 }
              exact_r = v_right.any? { |l| (((l[:x1] + l[:x2]) * 0.5) - xr).abs <= 1.0 && ([l[:y1], l[:y2]].min - yb).abs <= 1.0 && ([l[:y1], l[:y2]].max - yt).abs <= 1.0 }
              exact_b = h_bot.any? { |l| (((l[:y1] + l[:y2]) * 0.5) - yb).abs <= 1.0 && ([l[:x1], l[:x2]].min - xl).abs <= 1.0 && ([l[:x1], l[:x2]].max - xr).abs <= 1.0 }
              exact_t = h_top.any? { |l| (((l[:y1] + l[:y2]) * 0.5) - yt).abs <= 1.0 && ([l[:x1], l[:x2]].min - xl).abs <= 1.0 && ([l[:x1], l[:x2]].max - xr).abs <= 1.0 }

              support_score = (has_l ? 25.0 : 0.0) + (has_r ? 25.0 : 0.0) + (has_b ? 25.0 : 0.0) + (has_t ? 25.0 : 0.0) +
                              (exact_l ? 10.0 : 0.0) + (exact_r ? 10.0 : 0.0) + (exact_b ? 10.0 : 0.0) + (exact_t ? 10.0 : 0.0)

              touch_score = 0.0
              prims.each do |p|
                next if p[:kind] == :circle

                x1 = p[:x1]
                y1 = p[:y1]
                x2 = p[:x2]
                y2 = p[:y2]
                is_border_v = (x2 - x1).abs < 1.5 && (y2 - y1).abs >= lh * 0.72
                is_border_h = (y2 - y1).abs < 1.5 && (x2 - x1).abs >= lw * 0.72
                next if is_border_v || is_border_h

                [[x1, y1], [x2, y2]].each do |px, py|
                  next unless px.between?(xl - 2.0, xr + 2.0) && py.between?(yb - 2.0, yt + 2.0)

                  touch_score += 8.0 if (px - xl).abs <= 1.5 || (px - xr).abs <= 1.5
                  touch_score += 5.0 if (py - yb).abs <= 1.5 || (py - yt).abs <= 1.5
                end
              end

              # Ưu tiên nhích nhẹ về khung lớn hơn chút nếu điểm bằng nhau (nhằm bao phủ đúng mép cánh thay vì lọt thỏm mép hèm)
              total = support_score + touch_score + (lw * 0.001)
              if total > best_score
                best_score = total
                best_box = [xl, yb, xr, yt]
              end
            end
          end
        end
      end

      xl, yb, xr, yt = best_box
      leaf_w = (xr - xl).round(1)
      leaf_h = (yt - yb).round(1)
      return nil if leaf_w < 50.0 || leaf_h < 50.0

      # Xác định dày khuôn bao từ chân khuôn đáy hoặc chênh lệch ngoài-trong
      frame_w = 42.0
      foot_seg = lines.find do |l|
        (l[:y2] - l[:y1]).abs < 1.5 &&
          ((l[:y1] + l[:y2]) * 0.5) <= c_miny + 15.0 &&
          (l[:x2] - l[:x1]).abs.between?(25.0, 100.0) &&
          ([l[:x1], l[:x2]].min <= c_minx + 5.0 || [l[:x1], l[:x2]].max >= c_maxx - 5.0)
      end
      if foot_seg
        frame_w = (foot_seg[:x2] - foot_seg[:x1]).abs.round(1)
      elsif (cw - leaf_w) >= 40.0
        est_fw = ((cw - leaf_w) * 0.5).round(1)
        frame_w = est_fw if est_fw.between?(25.0, 110.0)
      end

      # Lọc chỉ giữ hình học nằm trong cánh, loại nét viền cánh / hèm dọc-ngang sát biên ngoài
      interior = []
      prims.each do |p|
        b = cad_prim_bounds(p)
        next unless b[0] >= xl - 3.0 && b[2] <= xr + 3.0 && b[1] >= yb - 3.0 && b[3] <= yt + 3.0

        local_p = shift_cad_prim_origin(p, xl, yb)
        next if cad_border_outline_segment?(local_p, leaf_w, leaf_h)

        interior << local_p
      end

      # Phát hiện ký hiệu Tay gạt / Ổ khóa 2D -> lọc bỏ hình minh họa và đưa Cạnh Khóa về bên trái (X = 0)
      interior, lock_mirrored = strip_cad_lock_symbol_and_align_left(interior, leaf_w, leaf_h)

      shapes = convert_cad_prims_to_shapes(interior, 40.0)
      thick_mm = 40.0
      jobs_cfg = build_jobs_summary_from_shapes(shapes, thick_mm)
      clean_id = 'cad_' + Digest::MD5.hexdigest("#{source_path}|#{title}|#{leaf_w}|#{leaf_h}|#{shapes.length}")[0, 10]
      mirror_note = lock_mirrored ? ' · đã xoay cạnh khóa về trái' : ''

      {
        'id' => clean_id,
        'name' => clean_door_title(title),
        'source' => File.basename(source_path.to_s),
        'updatedAt' => Time.now.strftime('%Y-%m-%d'),
        'params' => {
          'width' => leaf_w,
          'height' => leaf_h,
          'thickness' => thick_mm,
          'frameDepth' => 100,
          'frameWidth' => frame_w,
          'casingWidth' => 60,
          'rebateDepth' => 15,
          'gap' => 3.0,
          'doorType' => detect_door_type(shapes),
          'grainDir' => 'doc',
          'note' => "Cover từ CAD #{File.basename(source_path.to_s)} (#{shapes.length} nét CNC)#{mirror_note}"
        },
        'variables' => [],
        'jobs' => jobs_cfg,
        'shapes' => shapes,
        'guides' => []
      }
    end

    def shift_cad_prim_origin(p, ox, oy)
      case p[:kind]
      when :circle
        { kind: :circle, cx: (p[:cx] - ox).round(2), cy: (p[:cy] - oy).round(2), r: p[:r].round(2), layer: p[:layer], blk: p[:blk] }
      when :arc
        {
          kind: :arc,
          x1: (p[:x1] - ox).round(2), y1: (p[:y1] - oy).round(2),
          x2: (p[:x2] - ox).round(2), y2: (p[:y2] - oy).round(2),
          mx: (p[:mx] - ox).round(2), my: (p[:my] - oy).round(2),
          cx: (p[:cx] - ox).round(2), cy: (p[:cy] - oy).round(2),
          r: p[:r].round(2), layer: p[:layer], blk: p[:blk]
        }
      else
        {
          kind: :line,
          x1: (p[:x1] - ox).round(2), y1: (p[:y1] - oy).round(2),
          x2: (p[:x2] - ox).round(2), y2: (p[:y2] - oy).round(2),
          layer: p[:layer], blk: p[:blk]
        }
      end
    end

    def cad_border_outline_segment?(p, leaf_w, leaf_h)
      return false unless p[:kind] == :line

      x1 = p[:x1]
      y1 = p[:y1]
      x2 = p[:x2]
      y2 = p[:y2]
      dx = (x2 - x1).abs
      dy = (y2 - y1).abs
      return true if Math.hypot(dx, dy) < 1.0

      # Cạnh trùng khít sát mép cánh (<= 2mm cả 2 đầu mút)
      return true if x1 <= 2.0 && x2 <= 2.0
      return true if x1 >= (leaf_w - 2.0) && x2 >= (leaf_w - 2.0)
      return true if y1 <= 2.0 && y2 <= 2.0
      return true if y1 >= (leaf_h - 2.0) && y2 >= (leaf_h - 2.0)

      # Nét hèm / viền phụ song song gần biên trong vùng 15mm dài >= 75% cánh
      return true if dx < 1.5 && (x1 <= 15.0 || x1 >= leaf_w - 15.0) && dy >= leaf_h * 0.75
      return true if dy < 1.5 && (y1 <= 15.0 || y1 >= leaf_h - 15.0) && dx >= leaf_w * 0.75

      false
    end

    def explicit_cnc_cad_layer?(layer_name, blk_name)
      comb = "#{layer_name} #{blk_name}".downcase
      return true if comb =~ /^mn_|^abf_|^\d+_|_vbit|baoam|cat\s*trong|cutin|pocket|khoan|phay/

      false
    end

    def strip_cad_lock_symbol_and_align_left(prims, leaf_w, leaf_h)
      escutcheons = prims.select do |p|
        p[:kind] == :circle &&
          !explicit_cnc_cad_layer?(p[:layer], p[:blk]) &&
          p[:r].between?(14.0, 36.0) &&
          p[:cy].between?(leaf_h * 0.28, leaf_h * 0.68) &&
          (p[:cx] <= 165.0 || p[:cx] >= leaf_w - 165.0)
      end

      return [prims, false] if escutcheons.empty?

      avg_cx = escutcheons.inject(0.0) { |s, c| s + c[:cx] } / escutcheons.length
      lock_on_right = avg_cx > (leaf_w * 0.5)
      cys = escutcheons.map { |c| c[:cy] }
      zone_ymin = cys.min - 75.0
      zone_ymax = cys.max + 75.0
      if lock_on_right
        zone_xmin = avg_cx - 165.0
        zone_xmax = [avg_cx + 65.0, leaf_w + 2.0].min
      else
        zone_xmin = [avg_cx - 65.0, -2.0].max
        zone_xmax = avg_cx + 165.0
      end

      kept = prims.reject do |p|
        next false if explicit_cnc_cad_layer?(p[:layer], p[:blk])

        b = cad_prim_bounds(p)
        span_w = b[2] - b[0]
        span_h = b[3] - b[1]
        in_lock_box = b[0] >= zone_xmin && b[2] <= zone_xmax && b[1] >= zone_ymin && b[3] <= zone_ymax
        in_lock_box && span_w <= 175.0 && span_h <= 175.0
      end

      return [kept, false] unless lock_on_right

      mirrored = kept.map do |p|
        case p[:kind]
        when :circle
          { kind: :circle, cx: (leaf_w - p[:cx]).round(2), cy: p[:cy], r: p[:r], layer: p[:layer], blk: p[:blk] }
        when :arc
          {
            kind: :arc,
            x1: (leaf_w - p[:x1]).round(2), y1: p[:y1],
            x2: (leaf_w - p[:x2]).round(2), y2: p[:y2],
            mx: (leaf_w - p[:mx]).round(2), my: p[:my],
            cx: (leaf_w - p[:cx]).round(2), cy: p[:cy],
            r: p[:r], layer: p[:layer], blk: p[:blk]
          }
        else
          { kind: :line, x1: (leaf_w - p[:x1]).round(2), y1: p[:y1], x2: (leaf_w - p[:x2]).round(2), y2: p[:y2], layer: p[:layer], blk: p[:blk] }
        end
      end
      [mirrored, true]
    end

    def classify_cad_layer_to_job(layer_name, blk_name, thick_mm)
      comb = "#{layer_name} #{blk_name}".downcase
      if comb =~ /cut|cắt|cat_trong|cat\s*trong|kinh|kính|demkinh|okinh/
        { job: 'inside', layer_name: 'MN_Cắt Trong D5sz', depth: thick_mm, tool: 'T1' }
      elsif comb =~ /pocket|phay|baoam|phay_am|am\b|nền|nen\b/
        { job: 'pocket', layer_name: 'MN_PhayAm5mm', depth: 5.0, tool: 'T2' }
      else
        { job: 'center', layer_name: 'MN_lấy dao số 1 chạy giữa tâm sâu 5mm', depth: 3.0, tool: 'T1' }
      end
    end

    def cad_group_isolated_rects(line_prims)
      return [[], []] if line_prims.empty?

      n = line_prims.length
      visited = Array.new(n, false)
      rects = []
      leftovers = []

      (0...n).each do |i|
        next if visited[i]

        visited[i] = true
        queue = [i]
        comp = []
        until queue.empty?
          cur = queue.shift
          comp << line_prims[cur]
          p_cur = line_prims[cur]
          (0...n).each do |nxt|
            next if visited[nxt]

            p_nxt = line_prims[nxt]
            touch = [[p_cur[:x1], p_cur[:y1]], [p_cur[:x2], p_cur[:y2]]].any? do |ax, ay|
              [[p_nxt[:x1], p_nxt[:y1]], [p_nxt[:x2], p_nxt[:y2]]].any? do |bx, by|
                Math.hypot(ax - bx, ay - by) <= 0.6
              end
            end
            next unless touch

            visited[nxt] = true
            queue << nxt
          end
        end

        segs = comp.map { |lp| [[lp[:x1], lp[:y1]], [lp[:x2], lp[:y2]]] }
        if comp.length == 4 && axis_aligned_rect?(segs)
          xs = segs.flatten.each_slice(2).map { |pt| pt[0] }
          ys = segs.flatten.each_slice(2).map { |pt| pt[1] }
          rw = (xs.max - xs.min).round(1)
          rh = (ys.max - ys.min).round(1)
          if rw >= 10.0 && rh >= 10.0
            rects << { x: xs.min.round(1), y: ys.min.round(1), w: rw, h: rh }
            next
          end
        end
        leftovers.concat(comp)
      end

      [rects, leftovers]
    end

    def convert_cad_prims_to_shapes(prims, thick_mm)
      shapes = []
      seen = {}
      seq = 0

      by_job = {}
      prims.each do |p|
        meta = classify_cad_layer_to_job(p[:layer], p[:blk], thick_mm)
        jk = meta[:job]
        by_job[jk] ||= { meta: meta, prims: [] }
        by_job[jk][:prims] << p
      end

      by_job.each do |jk, bucket|
        meta = bucket[:meta]
        items = bucket[:prims]

        line_items = items.select { |p| p[:kind] == :line }
        arc_items = items.select { |p| p[:kind] == :arc }
        circle_items = items.select { |p| p[:kind] == :circle }

        circle_items.each do |c|
          next if c[:r] < 0.5

          key = "C|#{jk}|#{c[:cx].round(1)}|#{c[:cy].round(1)}|#{c[:r].round(1)}"
          next if seen[key]

          seen[key] = true
          seq += 1
          shapes << {
            'id' => "cad_#{seq}", 'type' => 'circle',
            'cx' => c[:cx].round(1), 'cy' => c[:cy].round(1), 'r' => c[:r].round(1),
            'job' => jk, 'layerName' => meta[:layer_name], 'depth' => meta[:depth], 'tool' => meta[:tool]
          }
        end

        arc_items.each do |a|
          p1 = [a[:x1].round(1), a[:y1].round(1)]
          p2 = [a[:x2].round(1), a[:y2].round(1)]
          next if Math.hypot(p2[0] - p1[0], p2[1] - p1[1]) < 0.5

          bulge = calc_bulge_2d(p1, p2, [a[:mx], a[:my]])
          if bulge.abs < 0.05
            line_items << { kind: :line, x1: p1[0], y1: p1[1], x2: p2[0], y2: p2[1], layer: a[:layer], blk: a[:blk] }
          else
            ordered = [p1, p2].sort
            key = "A|#{jk}|#{ordered[0][0]}|#{ordered[0][1]}|#{ordered[1][0]}|#{ordered[1][1]}|#{bulge.abs.round(1)}"
            next if seen[key]

            seen[key] = true
            seq += 1
            shapes << {
              'id' => "cad_#{seq}", 'type' => 'arc',
              'x1' => p1[0], 'y1' => p1[1], 'x2' => p2[0], 'y2' => p2[1], 'bulge' => bulge,
              'job' => jk, 'layerName' => meta[:layer_name], 'depth' => meta[:depth], 'tool' => meta[:tool]
            }
          end
        end

        rects, rem_lines = cad_group_isolated_rects(line_items)
        rects.each do |rc|
          key = "R|#{jk}|#{rc[:x]}|#{rc[:y]}|#{rc[:w]}|#{rc[:h]}"
          next if seen[key]

          seen[key] = true
          seq += 1
          shapes << {
            'id' => "cad_#{seq}", 'type' => 'rect',
            'x' => rc[:x], 'y' => rc[:y], 'w' => rc[:w], 'h' => rc[:h],
            'job' => jk, 'layerName' => meta[:layer_name], 'depth' => meta[:depth], 'tool' => meta[:tool]
          }
        end

        rem_lines.each do |l|
          p1 = [l[:x1].round(1), l[:y1].round(1)]
          p2 = [l[:x2].round(1), l[:y2].round(1)]
          next if Math.hypot(p2[0] - p1[0], p2[1] - p1[1]) < 1.0

          ordered = [p1, p2].sort
          key = "L|#{jk}|#{ordered[0][0]}|#{ordered[0][1]}|#{ordered[1][0]}|#{ordered[1][1]}"
          next if seen[key]

          seen[key] = true
          seq += 1
          shapes << {
            'id' => "cad_#{seq}", 'type' => 'line',
            'x1' => p1[0], 'y1' => p1[1], 'x2' => p2[0], 'y2' => p2[1],
            'job' => jk, 'layerName' => meta[:layer_name], 'depth' => meta[:depth], 'tool' => meta[:tool]
          }
        end
      end

      shapes
    end
  end
end
