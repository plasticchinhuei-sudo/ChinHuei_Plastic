# encoding: UTF-8
# frozen_string_literal: true

require 'sketchup.rb'

module MN_Door
  module Builder
    extend self

    OP_NAME = 'MN_Door - Vẽ Cánh Composite'.freeze unless const_defined?(:OP_NAME)
    LEAF_LAYER_NAME = 'MN_CanhCua'.freeze unless const_defined?(:LEAF_LAYER_NAME)
    FRAME_LAYER_NAME = 'MN_KhungComposite'.freeze unless const_defined?(:FRAME_LAYER_NAME)
    LOCK_MARK_LAYER_NAME = 'MN_Edge_Banding_CanhKhoa'.freeze unless const_defined?(:LOCK_MARK_LAYER_NAME)
    LOCK_EDGE_NAME = 'KHOA'.freeze unless const_defined?(:LOCK_EDGE_NAME)

    def build_door(payload)
      if defined?(MN_Door::TrialGuard)
        st = MN_Door::TrialGuard.check_status
        return error_res(st[:message]) unless st[:ok]
      end

      return error_res('Dữ liệu cánh không hợp lệ.') unless payload.is_a?(Hash)

      model = Sketchup.active_model
      return error_res('Không tìm thấy SketchUp active_model.') unless model

      params = payload['params'].is_a?(Hash) ? payload['params'] : {}
      jobs = payload['jobs'].is_a?(Hash) ? payload['jobs'] : {}
      shapes = payload['shapes'].is_a?(Array) ? payload['shapes'] : []

      w = to_num(params['width'])
      h = to_num(params['height'])
      t = to_num(params['thickness'])
      return error_res('Kích thước cánh (Rộng, Dài, Dày) bắt buộc > 0 mm.') if w <= 0.0 || h <= 0.0 || t <= 0.0

      kb = to_num(params['frameDepth'])
      dk = to_num(params['frameWidth'])
      nc = to_num(params['casingWidth'])
      hc = to_num(params['rebateDepth'])
      gap = to_num(params['gap'])
      door_name = params['note'].to_s.strip
      door_name = 'Cánh Composite' if door_name.empty?
      door_type = params['doorType'].to_s.strip
      door_type = 'composite_phang' if door_type.empty?

      cnc_created = 0
      cnc_subgroups = 0
      cnc_skipped = 0
      frame_built = false
      op_started = false
      leaf_group = nil
      frame_group = nil

      model.start_operation(OP_NAME, true)
      op_started = true
      begin
        untagged = resolve_untagged_layer(model)
        target_ents = model.entities

        mark_lock_disabled = params.key?('markLockEdge') && !params['markLockEdge'].nil? &&
                             (params['markLockEdge'] == false || params['markLockEdge'].to_s.strip == '0' || params['markLockEdge'].to_f == 0.0)

        leaf_group = build_leaf_solid(target_ents, model, untagged, door_name, door_type, w, t, h)
        if leaf_group && leaf_group.valid?
          leaf_group.set_attribute('MN_Door', 'door_type', door_type)
          leaf_group.set_attribute('MN_Door', 'width_mm', w)
          leaf_group.set_attribute('MN_Door', 'height_mm', h)
          leaf_group.set_attribute('MN_Door', 'thickness_mm', t)

          unless mark_lock_disabled
            tag_lock_edge_face(leaf_group, w, t, h)
            build_lock_edge_marker(leaf_group.entities, model, untagged, w, t, h)
          end

          cnc_created, cnc_subgroups, cnc_skipped = build_cnc_grouped_paths(leaf_group.entities, model, untagged, jobs, shapes, t)
        end

        if kb > 0.0 && dk > 0.0
          frame_group = build_composite_frame(target_ents, model, untagged, w, t, h, kb, dk, nc, hc, gap)
          frame_built = true
        end

        created_groups = [leaf_group, frame_group].compact.select { |g| g.valid? }
        unless created_groups.empty?
          model.selection.clear
          model.selection.add(*created_groups)
        end

        model.commit_operation
      rescue StandardError => e
        model.abort_operation if op_started
        return error_res("Lỗi dựng 3D: #{e.message}")
      end

      focus_created_door(model, created_groups)

      frame_note = frame_built ? "Khung #{kb.round(1)}x#{dk.round(1)} (#{FRAME_LAYER_NAME})" : 'Không khung (Value=0)'
      {
        'ok' => true,
        'message' => "Đã vẽ Cánh #{w.round(1)}x#{h.round(1)}x#{t.round(1)} mm (#{cnc_created} nét CNC x 2 mặt = #{cnc_subgroups}, #{frame_note}).",
        'stats' => {
          'width' => w,
          'height' => h,
          'thickness' => t,
          'cnc_created' => cnc_created,
          'cnc_subgroups' => cnc_subgroups,
          'cnc_skipped' => cnc_skipped,
          'frame_built' => frame_built
        }
      }
    end

    private

    def focus_created_door(model, created_groups)
      valid = Array(created_groups).select { |g| g && g.valid? }
      return if valid.empty?

      view = model.respond_to?(:active_view) ? model.active_view : nil
      return unless view

      bb = Geom::BoundingBox.new
      valid.each { |g| bb.add(g.bounds) }
      if !bb.empty? && bb.diagonal.to_f > 0.0
        target = bb.center
        dist = [bb.diagonal.to_f * 1.8, 1000.mm.to_f].max
        dir = Geom::Vector3d.new(-0.32, -1.0, 0.20)
        dir.normalize!
        eye = target.offset(dir, dist)
        view.camera.set(eye, target, Geom::Vector3d.new(0, 0, 1))
      end
      view.zoom(valid)
      view.invalidate
    rescue StandardError
      nil
    end

    def error_res(msg)
      { 'ok' => false, 'message' => msg.to_s }
    end

    def to_num(val)
      return 0.0 if val.nil?

      val.to_f
    rescue StandardError
      0.0
    end

    def resolve_untagged_layer(model)
      model.layers['Layer0'] || model.layers['Untagged'] || model.layers.first
    end

    def ensure_layer(model, name)
      clean = name.to_s.strip
      return resolve_untagged_layer(model) if clean.empty?

      model.layers[clean] || model.layers.add(clean)
    end

    def untag_raw_entities(entities, untagged)
      return unless untagged

      entities.each do |ent|
        next unless ent.valid?
        next if ent.is_a?(Sketchup::Group) || ent.is_a?(Sketchup::ComponentInstance)

        ent.layer = untagged if ent.layer != untagged
      end
    end

    def add_box(entities, x0, y0, z0, dx, dy, dz, untagged)
      return nil if dx <= 0.001 || dy <= 0.001 || dz <= 0.001

      pts = [
        Geom::Point3d.new(x0.mm, y0.mm, z0.mm),
        Geom::Point3d.new((x0 + dx).mm, y0.mm, z0.mm),
        Geom::Point3d.new((x0 + dx).mm, (y0 + dy).mm, z0.mm),
        Geom::Point3d.new(x0.mm, (y0 + dy).mm, z0.mm)
      ]
      face = entities.add_face(pts)
      return nil unless face && face.valid?

      face.reverse! if face.normal.z < 0.0
      face.pushpull(dz.mm)
      untag_raw_entities(entities, untagged)
      true
    end

    def build_leaf_solid(parent_ents, model, untagged, door_name, door_type, w, t, h)
      leaf_group = parent_ents.add_group
      leaf_group.name = door_name
      leaf_layer = ensure_layer(model, LEAF_LAYER_NAME)
      leaf_group.layer = leaf_layer if leaf_group.valid? && leaf_layer
      leaf_group.set_attribute('MN_Door', 'role', 'leaf')
      leaf_group.set_attribute('MN_Door', 'door_type', door_type)

      add_box(leaf_group.entities, 0.0, 0.0, 0.0, w, t, h, untagged)
      leaf_group
    end

    def tag_lock_edge_face(leaf_group, _w, _t, _h)
      return unless leaf_group && leaf_group.valid?

      leaf_group.entities.grep(Sketchup::Face).each do |f|
        next unless f.valid?
        next unless f.normal.x < -0.95 && f.bounds.center.x.to_mm.abs <= 0.5

        f.set_attribute('MN_Design_EdgeBanding', 'edge_type_name', LOCK_EDGE_NAME)
        f.set_attribute('MN_Design_EdgeBanding', 'edge_type_thick', 0.0)
        f.set_attribute('MN_Door', 'edge_role', 'lock_edge')
      end
      leaf_group.set_attribute('MN_Door', 'lock_edge', 'min_x')
      true
    end

    def build_lock_edge_marker(leaf_ents, model, untagged, w, t, h)
      return nil unless leaf_ents && w > 10.0 && h > 20.0

      mark_layer = ensure_layer(model, LOCK_MARK_LAYER_NAME)
      if mark_layer && mark_layer.respond_to?(:color=)
        mark_layer.color = Sketchup::Color.new(220, 38, 38) rescue nil
      end

      sub = leaf_ents.add_group
      return nil unless sub && sub.valid?

      sub.name = LOCK_MARK_LAYER_NAME
      sub.layer = mark_layer if mark_layer
      sub.set_attribute('MN_Door', 'role', 'lock_edge_mark')

      mid_z = h * 0.5
      half_h = [40.0, h * 0.12].min
      arrow_w = [34.0, w * 0.15].min
      bar_h = [60.0, h * 0.18].min

      faces_y = [0.0]
      faces_y << t if t > 0.001

      ents = sub.entities
      faces_y.each do |y_mm|
        yc = y_mm.mm
        ents.add_edges(
          Geom::Point3d.new(0.0, yc, (mid_z - bar_h).mm),
          Geom::Point3d.new(0.0, yc, (mid_z + bar_h).mm)
        )
        ents.add_edges(
          Geom::Point3d.new(0.0, yc, (mid_z - half_h).mm),
          Geom::Point3d.new(arrow_w.mm, yc, mid_z.mm),
          Geom::Point3d.new(0.0, yc, (mid_z + half_h).mm)
        )

        next unless w >= 80.0 && h >= 120.0

        kx0 = arrow_w + 10.0
        kx1 = kx0 + 18.0
        kz0 = mid_z - 16.0
        kz1 = mid_z + 16.0
        ents.add_edges(
          Geom::Point3d.new(kx0.mm, yc, kz0.mm),
          Geom::Point3d.new(kx0.mm, yc, kz1.mm)
        )
        ents.add_edges(
          Geom::Point3d.new(kx0.mm, yc, mid_z.mm),
          Geom::Point3d.new(kx1.mm, yc, kz1.mm)
        )
        ents.add_edges(
          Geom::Point3d.new(kx0.mm, yc, mid_z.mm),
          Geom::Point3d.new(kx1.mm, yc, kz0.mm)
        )
      end

      if t > 0.001
        ents.add_edges(
          Geom::Point3d.new(0.0, 0.0, mid_z.mm),
          Geom::Point3d.new(0.0, t.mm, mid_z.mm)
        )
      end

      untag_raw_entities(ents, untagged)
      sub
    end

    def resolve_shape_layer_and_depth(jobs, shape)
      job_key = shape['job'].to_s.strip
      job_cfg = jobs[job_key].is_a?(Hash) ? jobs[job_key] : {}

      raw_layer = shape['layerName'].to_s.strip
      layer_name = raw_layer.empty? ? job_cfg['layer'].to_s.strip : raw_layer
      return [nil, job_key, :none] if layer_name.empty?

      has_shape_depth = shape.key?('depth') && !shape['depth'].nil? && !shape['depth'].to_s.strip.empty?
      raw_depth = has_shape_depth ? shape['depth'] : job_cfg['depth']
      if !raw_depth.nil? && !raw_depth.to_s.strip.empty? && raw_depth.to_f <= 0.0
        return [nil, job_key, :skipped]
      end

      [layer_name, job_key, :ok]
    end

    CHAIN_SNAP_TOL_MM = 0.5 unless const_defined?(:CHAIN_SNAP_TOL_MM)
    MIN_SNAP_ADJUST_MM = 0.02 unless const_defined?(:MIN_SNAP_ADJUST_MM)

    def build_cnc_grouped_paths(leaf_ents, model, untagged, jobs, shapes, thickness_mm = 0.0)
      return [0, 0, 0] if shapes.nil? || shapes.empty? || !leaf_ents

      valid_items = []
      skipped = 0
      shapes.each do |shape|
        next unless shape.is_a?(Hash)

        layer_name, job_key, status = resolve_shape_layer_and_depth(jobs, shape)
        if status == :skipped
          skipped += 1
          next
        end
        next unless status == :ok

        valid_items << {
          shape: shape,
          layer_name: layer_name,
          job_key: job_key,
          make_face: (job_key == 'inside' || job_key == 'pocket')
        }
      end

      unique_items = dedupe_cnc_items(valid_items)
      return [0, 0, skipped] if unique_items.empty?

      chainable = []
      primitives = []
      unique_items.each do |item|
        stype = item[:shape]['type'].to_s
        if stype == 'line' || stype == 'arc'
          chainable << item
        else
          primitives << item
        end
      end

      faces_y = [[:front, 0.0]]
      t_val = thickness_mm.to_f
      faces_y << [:back, t_val] if t_val > 0.001

      created_shapes = 0
      total_subgroups = 0

      chain_buckets = {}
      chainable.each do |item|
        bucket_key = [item[:layer_name], item[:job_key], item[:make_face]]
        chain_buckets[bucket_key] ||= []
        chain_buckets[bucket_key] << item[:shape]
      end

      chain_buckets.each do |bucket_key, seg_shapes|
        layer_name, job_key, make_face = bucket_key
        cnc_layer = ensure_layer(model, layer_name)
        chains = group_connected_segments(seg_shapes)
        chains.each_with_index do |chain_segs, c_idx|
          snapped_segs = snap_chain_endpoints(chain_segs)
          chain_ok_any = false
          faces_y.each do |side, y_mm|
            sub = leaf_ents.add_group
            sub.name = "CNC_#{side}_#{job_key.empty? ? 'path' : job_key}_chain_#{c_idx + 1}"
            sub.layer = cnc_layer if sub.valid? && cnc_layer

            drawn = 0
            snapped_segs.each do |seg|
              drawn += 1 if draw_shape_geometry(sub.entities, seg, false, y_mm)
            end

            if drawn == 0 || sub.entities.length == 0
              sub.erase! if sub.valid?
              next
            end

            if make_face
              sub.entities.grep(Sketchup::Edge).each { |e| e.find_faces if e.valid? }
              sub.entities.grep(Sketchup::Face).each { |f| orient_face_on_y(f, y_mm) }
            end

            untag_raw_entities(sub.entities, untagged)
            total_subgroups += 1
            chain_ok_any = true
          end
          if chain_ok_any
            created_shapes += snapped_segs.length
          else
            skipped += snapped_segs.length
          end
        end
      end

      primitives.each do |item|
        status, sub_cnt = build_cnc_shape(leaf_ents, model, untagged, jobs, item[:shape], t_val)
        if status == :created
          created_shapes += 1
          total_subgroups += sub_cnt
        elsif status == :skipped
          skipped += 1
        end
      end

      [created_shapes, total_subgroups, skipped]
    end

    def cnc_item_signature(item)
      s = item[:shape]
      st = s['type'].to_s
      base = [item[:layer_name], item[:job_key], st]
      case st
      when 'line', 'arc'
        p1 = [to_num(s['x1']).round(1), to_num(s['y1']).round(1)]
        p2 = [to_num(s['x2']).round(1), to_num(s['y2']).round(1)]
        bulge = to_num(s['bulge'])
        if (p2 <=> p1) < 0
          p1, p2 = p2, p1
          bulge = -bulge
        end
        base + [p1, p2, bulge.round(1)]
      when 'rect'
        base + [to_num(s['x']).round(1), to_num(s['y']).round(1), to_num(s['w']).round(1), to_num(s['h']).round(1)]
      when 'circle'
        base + [to_num(s['cx']).round(1), to_num(s['cy']).round(1), to_num(s['r']).round(1)]
      else
        base + [to_num(s['x']).round(1), to_num(s['y']).round(1)]
      end
    end

    def dedupe_cnc_items(items)
      seen = {}
      out = []
      items.each do |item|
        sig = cnc_item_signature(item)
        next if seen[sig]

        seen[sig] = true
        out << item
      end
      out
    end

    def segment_endpoints(s)
      [
        [to_num(s['x1']), to_num(s['y1'])],
        [to_num(s['x2']), to_num(s['y2'])]
      ]
    end

    def segments_touch?(seg_a, seg_b)
      ep_a = segment_endpoints(seg_a)
      ep_b = segment_endpoints(seg_b)
      ep_a.any? do |ax, ay|
        ep_b.any? do |bx, by|
          Math.hypot(ax - bx, ay - by) <= CHAIN_SNAP_TOL_MM
        end
      end
    end

    def group_connected_segments(seg_shapes)
      n = seg_shapes.length
      return [] if n == 0

      visited = Array.new(n, false)
      chains = []
      (0...n).each do |i|
        next if visited[i]

        visited[i] = true
        queue = [i]
        comp = []
        until queue.empty?
          cur = queue.shift
          comp << seg_shapes[cur]
          (0...n).each do |nxt|
            next if visited[nxt]
            next unless segments_touch?(seg_shapes[cur], seg_shapes[nxt])

            visited[nxt] = true
            queue << nxt
          end
        end
        chains << comp
      end
      chains
    end

    def snap_chain_endpoints(chain_segs)
      return chain_segs if chain_segs.length <= 1

      copied = chain_segs.map { |s| s.dup }
      anchors = []
      copied.each do |seg|
        [['x1', 'y1'], ['x2', 'y2']].each do |kx, ky|
          px = to_num(seg[kx])
          py = to_num(seg[ky])
          anchor = anchors.find { |ax, ay| Math.hypot(px - ax, py - ay) <= CHAIN_SNAP_TOL_MM }
          if anchor
            d = Math.hypot(px - anchor[0], py - anchor[1])
            if d > MIN_SNAP_ADJUST_MM
              seg[kx] = anchor[0]
              seg[ky] = anchor[1]
            end
          else
            anchors << [px, py]
          end
        end
      end
      copied
    end

    def build_cnc_shape(leaf_ents, model, untagged, jobs, shape, thickness_mm = 0.0)
      layer_name, job_key, status = resolve_shape_layer_and_depth(jobs, shape)
      return [:skipped, 0] if status == :skipped
      return [:none, 0] unless status == :ok

      cnc_layer = ensure_layer(model, layer_name)
      stype = shape['type'].to_s.strip
      make_face = (job_key == 'inside' || job_key == 'pocket')

      faces_y = [[:front, 0.0]]
      t_val = thickness_mm.to_f
      faces_y << [:back, t_val] if t_val > 0.001

      created_cnt = 0
      faces_y.each do |side, y_mm|
        sub = leaf_ents.add_group
        sub.name = "CNC_#{side}_#{job_key.empty? ? 'path' : job_key}_#{stype}"
        sub.layer = cnc_layer if sub.valid? && cnc_layer

        built = draw_shape_geometry(sub.entities, shape, make_face, y_mm)
        unless built
          sub.erase! if sub.valid?
          next
        end

        untag_raw_entities(sub.entities, untagged)
        created_cnt += 1
      end

      return [:skipped, 0] if created_cnt == 0

      [:created, created_cnt]
    end

    def orient_face_on_y(face, y_mm)
      return unless face && face.valid?

      ny = face.normal.y
      return if ny.abs <= 0.01

      if y_mm > 0.001
        face.reverse! if ny < -0.01
      elsif ny > 0.01
        face.reverse!
      end
    end

    def draw_shape_geometry(ents, shape, make_face, y_mm = 0.0)
      y_coord = y_mm.to_f.mm
      case shape['type'].to_s
      when 'line'
        x1 = to_num(shape['x1'])
        y1 = to_num(shape['y1'])
        x2 = to_num(shape['x2'])
        y2 = to_num(shape['y2'])
        return false if Math.hypot(x2 - x1, y2 - y1) < 0.05

        edges = ents.add_edges(
          Geom::Point3d.new(x1.mm, y_coord, y1.mm),
          Geom::Point3d.new(x2.mm, y_coord, y2.mm)
        )
        edges && !edges.empty?
      when 'rect'
        rx = to_num(shape['x'])
        ry = to_num(shape['y'])
        rw = to_num(shape['w'])
        rh = to_num(shape['h'])
        return false if rw <= 0.05 || rh <= 0.05

        pts = [
          Geom::Point3d.new(rx.mm, y_coord, ry.mm),
          Geom::Point3d.new((rx + rw).mm, y_coord, ry.mm),
          Geom::Point3d.new((rx + rw).mm, y_coord, (ry + rh).mm),
          Geom::Point3d.new(rx.mm, y_coord, (ry + rh).mm)
        ]
        if make_face
          face = ents.add_face(pts)
          orient_face_on_y(face, y_mm)
          face && face.valid?
        else
          edges = ents.add_edges(pts[0], pts[1], pts[2], pts[3], pts[0])
          edges && !edges.empty?
        end
      when 'circle'
        cx = to_num(shape['cx'])
        cy = to_num(shape['cy'])
        r = to_num(shape['r'])
        return false if r <= 0.05

        center = Geom::Point3d.new(cx.mm, y_coord, cy.mm)
        normal = y_mm > 0.001 ? Geom::Vector3d.new(0, 1, 0) : Geom::Vector3d.new(0, -1, 0)
        edges = ents.add_circle(center, normal, r.mm, 32)
        return false unless edges && !edges.empty?

        if make_face && edges.first.valid?
          edges.first.find_faces
          ents.grep(Sketchup::Face).each { |f| orient_face_on_y(f, y_mm) }
        end
        true
      when 'arc'
        draw_arc_shape(ents, shape, y_mm)
      when 'point'
        px = to_num(shape['x'])
        py = to_num(shape['y'])
        pt = ents.add_cpoint(Geom::Point3d.new(px.mm, y_coord, py.mm))
        pt && pt.valid?
      else
        false
      end
    end

    def norm_angle(ang)
      two_pi = Math::PI * 2.0
      ((ang % two_pi) + two_pi) % two_pi
    end

    def draw_arc_shape(ents, shape, y_mm = 0.0)
      y_coord = y_mm.to_f.mm
      x1 = to_num(shape['x1'])
      y1 = to_num(shape['y1'])
      x2 = to_num(shape['x2'])
      y2 = to_num(shape['y2'])
      bulge = to_num(shape['bulge'])
      dx = x2 - x1
      dy = y2 - y1
      chord = Math.hypot(dx, dy)
      return false if chord < 0.05

      if bulge.abs < 0.05
        edges = ents.add_edges(
          Geom::Point3d.new(x1.mm, y_coord, y1.mm),
          Geom::Point3d.new(x2.mm, y_coord, y2.mm)
        )
        return edges && !edges.empty?
      end

      sagitta = bulge.abs
      r = (chord * chord) / (8.0 * sagitta) + (sagitta / 2.0)
      mx = (x1 + x2) / 2.0
      my = (y1 + y2) / 2.0
      nx = -dy / chord
      ny = dx / chord
      sign = bulge >= 0.0 ? 1.0 : -1.0
      dist_to_center = r - sagitta
      cx = mx - nx * sign * dist_to_center
      cy = my - ny * sign * dist_to_center

      a1 = Math.atan2(y1 - cy, x1 - cx)
      a2 = Math.atan2(y2 - cy, x2 - cx)
      mid_x = mx + nx * bulge
      mid_y = my + ny * bulge
      a_mid = Math.atan2(mid_y - cy, mid_x - cx)

      ccw_span_to_end = norm_angle(a2 - a1)
      ccw_span_to_mid = norm_angle(a_mid - a1)
      if ccw_span_to_mid <= ccw_span_to_end
        start_a = a1
        end_a = a1 + ccw_span_to_end
      else
        start_a = a2
        end_a = a2 + norm_angle(a1 - a2)
      end

      center = Geom::Point3d.new(cx.mm, y_coord, cy.mm)
      xaxis = Geom::Vector3d.new(1, 0, 0)
      normal = Geom::Vector3d.new(0, -1, 0)
      edges = ents.add_arc(center, xaxis, normal, r.mm, start_a, end_a, 24)
      edges && !edges.empty?
    end

    def build_composite_frame(parent_ents, model, untagged, w, t, h, kb, dk, nc, hc, gap)
      frame_group = parent_ents.add_group
      frame_group.name = 'Khung_Bao_Composite'
      frame_layer = ensure_layer(model, FRAME_LAYER_NAME)
      frame_group.layer = frame_layer if frame_group.valid? && frame_layer
      frame_group.set_attribute('MN_Door', 'role', 'frame')

      ents = frame_group.entities
      gap_eff = gap >= 0.0 ? gap : 0.0
      top_z = h + gap_eff

      # 1. Khung bao trái, phải, trên (dày dk, rộng/sâu kb)
      add_box(ents, -gap_eff - dk, 0.0, 0.0, dk, kb, top_z, untagged)
      add_box(ents, w + gap_eff, 0.0, 0.0, dk, kb, top_z, untagged)
      add_box(ents, -gap_eff - dk, 0.0, top_z, w + (gap_eff + dk) * 2.0, kb, dk, untagged)

      # 2. Hèm chặn cửa (chỉ dựng khi hc > 0 — Value=0 tắt hèm)
      if hc > 0.0 && kb > t + 1.0
        stop_depth = [18.0, kb - t].min
        add_box(ents, -gap_eff, t, 0.0, hc, stop_depth, top_z, untagged)
        add_box(ents, w + gap_eff - hc, t, 0.0, hc, stop_depth, top_z, untagged)
        add_box(ents, -gap_eff, t, top_z - hc, w + gap_eff * 2.0, stop_depth, hc, untagged)
      end

      # 3. Nẹp chỉ L trước/sau (chỉ dựng khi nc > 0 — Value=0 tắt nẹp)
      return frame_group unless nc > 0.0

      casing_thick = 12.0
      overlap = [15.0, dk].min
      outer_x_left = -gap_eff - overlap - nc
      outer_x_right = w + gap_eff + overlap
      total_casing_w = w + (gap_eff + overlap + nc) * 2.0
      top_casing_z = h + gap_eff + overlap

      [0.0 - casing_thick, kb].each do |cy|
        add_box(ents, outer_x_left, cy, 0.0, nc, casing_thick, top_casing_z, untagged)
        add_box(ents, outer_x_right, cy, 0.0, nc, casing_thick, top_casing_z, untagged)
        add_box(ents, outer_x_left, cy, top_casing_z, total_casing_w, casing_thick, nc, untagged)
      end

      frame_group
    end
  end
end
