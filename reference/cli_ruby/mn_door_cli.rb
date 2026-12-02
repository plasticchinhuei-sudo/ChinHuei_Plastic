# encoding: UTF-8
# frozen_string_literal: true

$LOAD_PATH.unshift(__dir__) unless $LOAD_PATH.include?(__dir__)
require 'sketchup'
require 'json'

CODE_ROOT = File.expand_path('../original/mn_door/data/code', __dir__)
DATA_ROOT = File.expand_path('../original/mn_door/data', __dir__)

module MN_Door
  DATA_DIR = DATA_ROOT unless const_defined?(:DATA_DIR)
  def self.normalize_fs_path(p)
    p.to_s.tr('\\', '/')
  end
end

require File.join(CODE_ROOT, 'converter')
require File.join(CODE_ROOT, 'builder')

def symbol_keys_cad_prim(h)
  kind = h['kind'].to_s.to_sym
  out = {
    kind: kind,
    layer: h['layer'].to_s,
    blk: h['blk'].to_s
  }
  %w[x1 y1 x2 y2 mx my cx cy r].each do |k|
    out[k.to_sym] = h[k].to_f if h.key?(k)
  end
  out
end

def sym_job_shape_items(items)
  items.map do |it|
    {
      shape: it['shape'],
      layer_name: it['layer_name'].to_s,
      job_key: it['job_key'].to_s,
      make_face: !!it['make_face']
    }
  end
end

def compute_frame_boxes_exact(input)
  params = input['params'].is_a?(Hash) ? input['params'] : input
  w = params['width'].to_f
  h = params['height'].to_f
  t = params['thickness'].to_f
  kb = params['frameDepth'].to_f
  dk = params['frameWidth'].to_f
  nc = params['casingWidth'].to_f
  hc = params['rebateDepth'].to_f
  gap = params['gap'].to_f

  if w <= 0.0 || h <= 0.0 || t <= 0.0
    return { 'ok' => false, 'message' => 'Kích thước cánh (Rộng, Dài, Dày) bắt buộc > 0 mm.' }
  end

  boxes = []
  boxes << { 'role' => 'leaf', 'layer' => 'MN_CanhCua', 'x' => 0.0, 'y' => 0.0, 'z' => 0.0, 'dx' => w, 'dy' => t, 'dz' => h }

  frame_built = false
  if kb > 0.0 && dk > 0.0
    frame_built = true
    gap_eff = gap >= 0.0 ? gap : 0.0
    top_z = h + gap_eff

    boxes << { 'role' => 'jamb_left', 'layer' => 'MN_KhungComposite', 'x' => -gap_eff - dk, 'y' => 0.0, 'z' => 0.0, 'dx' => dk, 'dy' => kb, 'dz' => top_z }
    boxes << { 'role' => 'jamb_right', 'layer' => 'MN_KhungComposite', 'x' => w + gap_eff, 'y' => 0.0, 'z' => 0.0, 'dx' => dk, 'dy' => kb, 'dz' => top_z }
    boxes << { 'role' => 'jamb_top', 'layer' => 'MN_KhungComposite', 'x' => -gap_eff - dk, 'y' => 0.0, 'z' => top_z, 'dx' => w + (gap_eff + dk) * 2.0, 'dy' => kb, 'dz' => dk }

    if hc > 0.0 && kb > t + 1.0
      stop_depth = [18.0, kb - t].min
      boxes << { 'role' => 'stop_left', 'layer' => 'MN_KhungComposite', 'x' => -gap_eff, 'y' => t, 'z' => 0.0, 'dx' => hc, 'dy' => stop_depth, 'dz' => top_z }
      boxes << { 'role' => 'stop_right', 'layer' => 'MN_KhungComposite', 'x' => w + gap_eff - hc, 'y' => t, 'z' => 0.0, 'dx' => hc, 'dy' => stop_depth, 'dz' => top_z }
      boxes << { 'role' => 'stop_top', 'layer' => 'MN_KhungComposite', 'x' => -gap_eff, 'y' => t, 'z' => top_z - hc, 'dx' => w + gap_eff * 2.0, 'dy' => stop_depth, 'dz' => hc }
    end

    if nc > 0.0
      casing_thick = 12.0
      overlap = [15.0, dk].min
      outer_x_left = -gap_eff - overlap - nc
      outer_x_right = w + gap_eff + overlap
      total_casing_w = w + (gap_eff + overlap + nc) * 2.0
      top_casing_z = h + gap_eff + overlap
      [0.0 - casing_thick, kb].each_with_index do |cy, idx|
        side = idx == 0 ? 'front' : 'back'
        boxes << { 'role' => "casing_#{side}_left", 'layer' => 'MN_KhungComposite', 'x' => outer_x_left, 'y' => cy, 'z' => 0.0, 'dx' => nc, 'dy' => casing_thick, 'dz' => top_casing_z }
        boxes << { 'role' => "casing_#{side}_right", 'layer' => 'MN_KhungComposite', 'x' => outer_x_right, 'y' => cy, 'z' => 0.0, 'dx' => nc, 'dy' => casing_thick, 'dz' => top_casing_z }
        boxes << { 'role' => "casing_#{side}_top", 'layer' => 'MN_KhungComposite', 'x' => outer_x_left, 'y' => cy, 'z' => top_casing_z, 'dx' => total_casing_w, 'dy' => casing_thick, 'dz' => nc }
      end
    end
  end

  { 'ok' => true, 'frame_built' => frame_built, 'boxes' => boxes }
end

cmd = ARGV[0].to_s
raw_in = $stdin.read
input = raw_in.strip.empty? ? {} : JSON.parse(raw_in)

case cmd
when 'parametrize'
  tpl = JSON.parse(JSON.generate(input))
  out = MN_Door::Converter.parametrize_template!(tpl)
  puts JSON.generate(out)
when 'dedupe-shapes'
  shapes = input['shapes'] || []
  w = input['width'].to_f
  puts JSON.generate(MN_Door::Converter.dedupe_shapes_list(shapes, w))
when 'dedupe-templates'
  list = input['templates'] || []
  puts JSON.generate(MN_Door::Converter.deduplicate_templates(list))
when 'cad-extract'
  prims = Array(input['prims']).map { |h| symbol_keys_cad_prim(h) }
  scale = MN_Door::Converter.send(:detect_cad_scale_to_mm, prims)
  scaled = MN_Door::Converter.send(:scale_cad_prims_2d, prims, scale)
  tpls = MN_Door::Converter.send(:extract_cad_door_templates, scaled, input['base_name'] || 'CAD', input['source_path'] || 'sample.dxf')
  # Normalize updatedAt to fixed date for deterministic CLI replay comparison
  tpls.each { |t| t['updatedAt'] = '2026-11-21' if t.is_a?(Hash) }
  puts JSON.generate({ 'scale' => scale, 'templates' => tpls })
when 'cnc-group'
  jobs = input['jobs'] || {}
  shapes = input['shapes'] || []
  t_mm = input['thickness'].to_f
  valid_items = []
  skipped = 0
  shapes.each do |s|
    next unless s.is_a?(Hash)
    layer_name, job_key, status = MN_Door::Builder.send(:resolve_shape_layer_and_depth, jobs, s)
    if status == :skipped
      skipped += 1
      next
    end
    next unless status == :ok
    valid_items << { shape: s, layer_name: layer_name, job_key: job_key, make_face: (job_key == 'inside' || job_key == 'pocket') }
  end
  unique_items = MN_Door::Builder.send(:dedupe_cnc_items, valid_items)
  chainable = unique_items.select { |it| %w[line arc].include?(it[:shape]['type'].to_s) }
  primitives = unique_items.reject { |it| %w[line arc].include?(it[:shape]['type'].to_s) }
  buckets = {}
  chainable.each do |it|
    bk = [it[:layer_name], it[:job_key], it[:make_face]]
    buckets[bk] ||= []
    buckets[bk] << it[:shape]
  end
  grouped = []
  buckets.each do |bk, segs|
    chains = MN_Door::Builder.send(:group_connected_segments, segs)
    snapped = chains.map { |c| MN_Door::Builder.send(:snap_chain_endpoints, c) }
    grouped << { 'layer' => bk[0], 'job' => bk[1], 'make_face' => bk[2], 'chains' => snapped }
  end
  out_prims = primitives.map { |it| { 'layer' => it[:layer_name], 'job' => it[:job_key], 'make_face' => it[:make_face], 'shape' => it[:shape] } }
  puts JSON.generate({ 'skipped' => skipped, 'grouped_chains' => grouped, 'primitives' => out_prims, 'thickness' => t_mm })
when 'frame-boxes'
  puts JSON.generate(compute_frame_boxes_exact(input))
else
  warn "Unknown command: #{cmd}"
  exit 2
end
