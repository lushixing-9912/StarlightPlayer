use eframe::egui::{self, epaint::PaintCallbackInfo};
use egui_glow::Painter;
use glow::HasContext;
use std::os::raw::c_void;
use std::sync::{Arc, Mutex};

use crate::mpv::{
    MpvOpenGlFbo, MpvRenderParam, RenderFn, UpdateFn, MPV_RENDER_PARAM_FLIP_Y,
    MPV_RENDER_PARAM_OPENGL_FBO,
};

const VERT_SRC: &str = r#"#version 330 core
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec2 a_uv;
out vec2 v_uv;
void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

const FRAG_SRC: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 o_color;
uniform sampler2D u_tex;
void main() {
    vec3 c = texture(u_tex, v_uv).rgb;
    o_color = vec4(c, 1.0);
}
"#;

pub struct GlVideo {
    mpv_ctx: usize,
    render_fn: RenderFn,
    update_fn: UpdateFn,
    program: Option<glow::NativeProgram>,
    vao: Option<glow::NativeVertexArray>,
    vbo: Option<glow::NativeBuffer>,
    fbo: Option<glow::NativeFramebuffer>,
    tex: Option<glow::NativeTexture>,
    size: (i32, i32),
    force_render: bool,
    pub has_frame: bool,
    pub last_error: Option<String>,
}

// 这些句柄只在持有当前 OpenGL 上下文的 UI 渲染线程里访问。
unsafe impl Send for GlVideo {}

impl GlVideo {
    pub fn new(mpv_ctx: usize, render_fn: RenderFn, update_fn: UpdateFn) -> Self {
        Self {
            mpv_ctx,
            render_fn,
            update_fn,
            program: None,
            vao: None,
            vbo: None,
            fbo: None,
            tex: None,
            size: (0, 0),
            force_render: true,
            has_frame: false,
            last_error: None,
        }
    }

    fn init_gl(&mut self, gl: &glow::Context) -> Result<(), String> {
        unsafe {
            let shader = |ty: u32, src: &str| -> Result<glow::NativeShader, String> {
                let s = gl.create_shader(ty)?;
                gl.shader_source(s, src);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    let log = gl.get_shader_info_log(s);
                    gl.delete_shader(s);
                    return Err(format!("着色器编译失败：{log}"));
                }
                Ok(s)
            };
            let vs = shader(glow::VERTEX_SHADER, VERT_SRC)?;
            let fs = shader(glow::FRAGMENT_SHADER, FRAG_SRC)?;
            let prog = gl.create_program()?;
            gl.attach_shader(prog, vs);
            gl.attach_shader(prog, fs);
            gl.link_program(prog);
            if !gl.get_program_link_status(prog) {
                let log = gl.get_program_info_log(prog);
                gl.delete_program(prog);
                gl.delete_shader(vs);
                gl.delete_shader(fs);
                return Err(format!("着色器链接失败：{log}"));
            }
            gl.detach_shader(prog, vs);
            gl.detach_shader(prog, fs);
            gl.delete_shader(vs);
            gl.delete_shader(fs);

            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            // pos.xy, uv.xy
            let verts: [f32; 16] = [
                -1.0, -1.0, 0.0, 0.0,
                 1.0, -1.0, 1.0, 0.0,
                -1.0,  1.0, 0.0, 1.0,
                 1.0,  1.0, 1.0, 1.0,
            ];
            let bytes = std::slice::from_raw_parts(verts.as_ptr() as *const u8, verts.len() * 4);
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
            let stride = 4 * std::mem::size_of::<f32>() as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 8);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);

            self.program = Some(prog);
            self.vao = Some(vao);
            self.vbo = Some(vbo);
        }
        Ok(())
    }

    fn ensure_target(&mut self, gl: &glow::Context, w: i32, h: i32) -> Result<(), String> {
        if self.fbo.is_some() && self.tex.is_some() && self.size == (w, h) {
            return Ok(());
        }
        unsafe {
            if self.tex.is_none() {
                self.tex = Some(gl.create_texture()?);
            }
            if self.fbo.is_none() {
                self.fbo = Some(gl.create_framebuffer()?);
            }
            let tex = self.tex.unwrap();
            let fbo = self.fbo.unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w,
                h,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("视频离屏帧缓冲不完整：0x{status:x}"));
            }
            self.size = (w, h);
            self.force_render = true;
        }
        Ok(())
    }

    fn reset_state_for_mpv(&self, gl: &glow::Context) {
        unsafe {
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::CULL_FACE);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
            gl.use_program(None);
            gl.bind_texture(glow::TEXTURE_2D, None);
        }
    }

    pub fn paint(&mut self, info: PaintCallbackInfo, painter: &Painter) {
        let gl = painter.gl();
        if self.mpv_ctx == 0 {
            return;
        }
        let vp = info.viewport_in_pixels();
        let w = vp.width_px.max(1);
        let h = vp.height_px.max(1);
        if let Err(e) = self.init_gl(gl) {
            self.last_error = Some(e);
            return;
        }
        if let Err(e) = self.ensure_target(gl, w, h) {
            self.last_error = Some(e);
            return;
        }
        let (Some(program), Some(vao), Some(fbo), Some(tex)) = (self.program, self.vao, self.fbo, self.tex) else {
            return;
        };

        let prev_fbo = unsafe { gl.get_parameter_i32(glow::FRAMEBUFFER_BINDING) };
        let flags = unsafe { (self.update_fn)(self.mpv_ctx as *mut c_void) };
        let need_render = (flags & 1) != 0 || self.force_render || !self.has_frame;

        if need_render {
            unsafe {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                gl.viewport(0, 0, w, h);
            }
            self.reset_state_for_mpv(gl);
            let mut target = MpvOpenGlFbo {
                fbo: fbo.0.get() as i32,
                w,
                h,
                internal_format: glow::RGBA8 as i32,
            };
            let mut flip: i32 = 1;
            let mut params = [
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_OPENGL_FBO,
                    data: &mut target as *mut _ as *mut c_void,
                },
                MpvRenderParam {
                    type_: MPV_RENDER_PARAM_FLIP_Y,
                    data: &mut flip as *mut i32 as *mut c_void,
                },
                MpvRenderParam {
                    type_: 0,
                    data: std::ptr::null_mut(),
                },
            ];
            let rc = unsafe { (self.render_fn)(self.mpv_ctx as *mut c_void, params.as_mut_ptr()) };
            if rc < 0 {
                self.last_error = Some(format!("mpv 渲染失败（错误码 {rc}）"));
            } else {
                self.has_frame = true;
                self.force_render = false;
                self.last_error = None;
            }
        }

        // 把离屏帧画到 egui 当前帧缓冲里
        unsafe {
            gl.bind_framebuffer(
                glow::FRAMEBUFFER,
                if prev_fbo == 0 {
                    None
                } else {
                    std::num::NonZeroU32::new(prev_fbo as u32).map(glow::NativeFramebuffer)
                },
            );
            gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(program));
            if let Some(loc) = gl.get_uniform_location(program, "u_tex") {
                gl.uniform_1_i32(Some(&loc), 0);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.bind_vertex_array(Some(vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.bind_vertex_array(None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.use_program(None);
        }
    }

    pub fn free(&mut self, gl: &glow::Context) {
        unsafe {
            if let Some(p) = self.program.take() {
                gl.delete_program(p);
            }
            if let Some(v) = self.vbo.take() {
                gl.delete_buffer(v);
            }
            if let Some(a) = self.vao.take() {
                gl.delete_vertex_array(a);
            }
            if let Some(f) = self.fbo.take() {
                gl.delete_framebuffer(f);
            }
            if let Some(t) = self.tex.take() {
                gl.delete_texture(t);
            }
        }
    }
}

pub fn add_video_callback(ui: &mut egui::Ui, rect: egui::Rect, video: Arc<Mutex<GlVideo>>) {
    let callback = egui::PaintCallback {
        rect,
        callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
            if let Ok(mut g) = video.lock() {
                g.paint(info, painter);
            }
        })),
    };
    ui.painter().add(callback);
}