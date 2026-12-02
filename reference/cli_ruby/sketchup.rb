# Minimal SketchUp API stub for running verbatim converter.rb and builder.rb in Ruby 3.2 CLI
class Numeric
  def mm
    self.to_f / 25.4
  end

  def to_mm
    self.to_f * 25.4
  end
end

module Sketchup
  def self.active_model
    nil
  end

  def self.require(path)
    Kernel.require(path)
  end
end

module Geom
  class Point3d
    attr_reader :x, :y, :z
    def initialize(x = 0.0, y = 0.0, z = 0.0)
      @x = x.to_f
      @y = y.to_f
      @z = z.to_f
    end
  end

  class Vector3d
    attr_reader :x, :y, :z
    def initialize(x = 0.0, y = 0.0, z = 0.0)
      @x = x.to_f
      @y = y.to_f
      @z = z.to_f
    end
  end
end
