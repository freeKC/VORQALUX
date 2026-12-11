//! Bandeau d'informations dessiné par egui dans la marge inférieure, JAMAIS sur le canvas :
//! toutes les formes sont découpées (clip) au rectangle du bandeau, ce que le moteur de rendu
//! d'egui applique en rectangle de ciseaux GPU.

use egui::{Align2, Color32, FontId, Pos2, Rect, Vec2};
use vorqalux_tx::p0::Rect as PxRect;

pub struct Overlay {
    ctx: egui::Context,
    renderer: egui_wgpu::Renderer,
    screen: egui_wgpu::ScreenDescriptor,
    band: Rect,
    font_px: f32,
    primitives: Vec<egui::ClippedPrimitive>,
    pending_free: Vec<egui::TextureId>,
}

impl Overlay {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: (u32, u32),
        band: PxRect,
    ) -> Overlay {
        let renderer = egui_wgpu::Renderer::new(
            device,
            format,
            egui_wgpu::RendererOptions {
                dithering: false,
                ..egui_wgpu::RendererOptions::default()
            },
        );
        let band = Rect::from_min_size(
            Pos2::new(band.x as f32, band.y as f32),
            Vec2::new(band.w as f32, band.h as f32),
        );
        // Trois lignes dans le bandeau, police de 14 à 26 px.
        let font_px = (band.height() / 4.2).clamp(12.0, 26.0);
        Overlay {
            ctx: egui::Context::default(),
            renderer,
            screen: egui_wgpu::ScreenDescriptor {
                size_in_pixels: [size.0, size.1],
                pixels_per_point: 1.0,
            },
            band,
            font_px,
            primitives: Vec::new(),
            pending_free: Vec::new(),
        }
    }

    /// Recalcule les formes du texte (≈ 4 fois par seconde).
    pub fn set_text(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, lines: &[String]) {
        let mut raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(
                    self.screen.size_in_pixels[0] as f32,
                    self.screen.size_in_pixels[1] as f32,
                ),
            )),
            ..Default::default()
        };
        raw.viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(1.0);
        let band = self.band;
        let font = FontId::proportional(self.font_px);
        let line_h = self.font_px * 1.3;
        // Gris discret sur le fond 0,5 : lisible sans flash lumineux.
        let color = Color32::from_gray(110);
        let mut out = self.ctx.run_ui(raw, |ui| {
            let painter = ui.painter().with_clip_rect(band);
            for (i, line) in lines.iter().enumerate() {
                let pos = Pos2::new(band.left() + 2.0, band.top() + 2.0 + i as f32 * line_h);
                painter.text(pos, Align2::LEFT_TOP, line, font.clone(), color);
            }
        });
        for (id, deltas) in out.textures_delta.set.drain() {
            for delta in deltas {
                self.renderer.update_texture(device, queue, id, &delta);
            }
        }
        self.pending_free.extend(out.textures_delta.free.drain());
        self.primitives = self
            .ctx
            .tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let extra =
            self.renderer
                .update_buffers(device, queue, encoder, &self.primitives, &self.screen);
        if !extra.is_empty() {
            queue.submit(extra);
        }
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass<'static>) {
        self.renderer.render(pass, &self.primitives, &self.screen);
    }

    pub fn after_submit(&mut self) {
        for id in self.pending_free.drain(..) {
            self.renderer.free_texture(&id);
        }
    }
}
