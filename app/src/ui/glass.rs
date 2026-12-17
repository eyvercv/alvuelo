//! The navigation bar's glass: it bends what scrolls under it instead of only
//! blurring it.
//!
//! The bend profile (bezel curve and smooth corner normals) is adapted from
//! `svgGlass` in the liquid-glass skill, MIT, see LICENSE-LIQUID-GLASS.

use super::theme::Palette;
use eframe::{egui, egui_glow, glow};
use egui::{Color32, CornerRadius, Rect, Shadow, Stroke, StrokeKind};
use glow::HasContext;
use std::sync::{Arc, Mutex};

const VERTEX: &str = "#version 140
void main() {
    vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}";

const FRAGMENT: &str = "#version 140
uniform sampler2D back;
uniform vec2 origin, size, margin;
uniform vec3 tint;
uniform float scale, opacity;
out vec4 color;

vec3 at(vec2 p) {
    return texture(back, (p + margin) / vec2(textureSize(back, 0))).rgb;
}
vec3 soft(vec2 p) {
    float r = 2.2 * scale;
    vec3 sum = at(p) * 2.0;
    for (int i = 0; i < 8; i++) {
        float a = float(i) * 0.7853982;
        sum += at(p + vec2(cos(a), sin(a)) * r);
        sum += at(p + vec2(cos(a + 0.39), sin(a + 0.39)) * r * 2.1) * 0.6;
    }
    return sum / 14.8;
}
void main() {
    vec2 p = gl_FragCoord.xy - origin;
    vec2 h = size * 0.5, q = p - h;
    float r = min(h.x, h.y);
    vec2 c = max(abs(q) - (h - r), 0.0) * sign(q);
    float depth = r - length(c);
    float k = 1.0 - clamp(depth / (r * 0.95), 0.0, 1.0);
    float bend = k * k * 0.45 + (1.0 - sqrt(max(1.0 - k * k, 0.0))) * 0.55;
    vec2 n = c / max(length(c), 0.001);
    vec2 push = n * bend * 18.0 * scale;
    vec3 seen = vec3(soft(p + push * 0.94).r, soft(p + push).g, soft(p + push * 1.06).b);
    vec3 glass = mix(seen, tint, opacity);
    float rim = smoothstep(2.2 * scale, 0.0, depth);
    float light = 0.35 + 0.65 * abs(dot(n, normalize(vec2(-0.6, 0.8))));
    glass += rim * light * 0.22;
    float edge = clamp(depth + 0.5, 0.0, 1.0);
    color = vec4(glass * edge, edge);
}";

struct Program {
    program: glow::Program,
    vertices: glow::VertexArray,
    texture: glow::Texture,
    size: (i32, i32),
}

/// Lives as long as the window; clone freely.
#[derive(Clone, Default)]
pub struct Glass(Arc<Mutex<Option<Program>>>);

impl Glass {
    pub fn new(gl: Option<&Arc<glow::Context>>) -> Self {
        let program = gl.and_then(|gl| match unsafe { build(gl) } {
            Ok(program) => Some(program),
            Err(error) => {
                log::warn!("The bar falls back to an opaque one: {error}");
                None
            }
        });
        Self(Arc::new(Mutex::new(program)))
    }

    pub fn destroy(&self, gl: &glow::Context) {
        if let Some(p) = self.0.lock().unwrap().take() {
            unsafe {
                gl.delete_program(p.program);
                gl.delete_vertex_array(p.vertices);
                gl.delete_texture(p.texture);
            }
        }
    }

    /// Paints a glass pill over everything painted so far. Opaque when the
    /// graphics driver cannot, or when the user turned transparency off.
    pub fn paint(&self, painter: &egui::Painter, rect: Rect, p: &Palette, transparent: bool) {
        let radius = CornerRadius::same((rect.height() / 2.0) as u8);
        painter.add(
            Shadow {
                offset: [0, 4],
                blur: 18,
                spread: 0,
                color: Color32::from_black_alpha(if p.dark { 110 } else { 30 }),
            }
            .as_shape(rect, radius),
        );
        if transparent && self.0.lock().unwrap().is_some() {
            let state = self.0.clone();
            let tint = [p.surface.r(), p.surface.g(), p.surface.b()].map(|c| c as f32 / 255.0);
            let opacity = if p.dark { 0.66 } else { 0.62 };
            painter.add(egui::PaintCallback {
                rect,
                callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
                    if let Some(program) = state.lock().unwrap().as_mut() {
                        unsafe { draw(painter.gl(), program, &info, tint, opacity) }
                    }
                })),
            });
        } else {
            painter.rect_filled(rect, radius, p.surface);
        }
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, p.border.gamma_multiply(0.8)),
            StrokeKind::Inside,
        );
    }
}

unsafe fn build(gl: &glow::Context) -> Result<Program, String> {
    let program = gl.create_program()?;
    for (kind, source) in [
        (glow::VERTEX_SHADER, VERTEX),
        (glow::FRAGMENT_SHADER, FRAGMENT),
    ] {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            return Err(gl.get_shader_info_log(shader));
        }
        gl.attach_shader(program, shader);
        // Freed together with the program.
        gl.delete_shader(shader);
    }
    gl.link_program(program);
    if !gl.get_program_link_status(program) {
        return Err(gl.get_program_info_log(program));
    }
    Ok(Program {
        program,
        vertices: gl.create_vertex_array()?,
        texture: gl.create_texture()?,
        size: (0, 0),
    })
}

unsafe fn draw(
    gl: &glow::Context,
    p: &mut Program,
    info: &egui::PaintCallbackInfo,
    tint: [f32; 3],
    opacity: f32,
) {
    let view = info.viewport_in_pixels();
    let scale = info.pixels_per_point;
    let margin = (24.0 * scale) as i32;
    let size = (view.width_px + margin * 2, view.height_px + margin * 2);
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(p.texture));
    if p.size != size {
        p.size = size;
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            size.0,
            size.1,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        }
    }
    gl.copy_tex_sub_image_2d(
        glow::TEXTURE_2D,
        0,
        0,
        0,
        view.left_px - margin,
        view.from_bottom_px - margin,
        size.0,
        size.1,
    );
    gl.use_program(Some(p.program));
    let at = |name: &str| gl.get_uniform_location(p.program, name);
    gl.uniform_1_i32(at("back").as_ref(), 0);
    gl.uniform_2_f32(
        at("origin").as_ref(),
        view.left_px as f32,
        view.from_bottom_px as f32,
    );
    gl.uniform_2_f32(
        at("size").as_ref(),
        view.width_px as f32,
        view.height_px as f32,
    );
    gl.uniform_2_f32(at("margin").as_ref(), margin as f32, margin as f32);
    gl.uniform_3_f32(at("tint").as_ref(), tint[0], tint[1], tint[2]);
    gl.uniform_1_f32(at("scale").as_ref(), scale);
    gl.uniform_1_f32(at("opacity").as_ref(), opacity);
    gl.bind_vertex_array(Some(p.vertices));
    gl.draw_arrays(glow::TRIANGLES, 0, 3);
    gl.bind_vertex_array(None);
}
