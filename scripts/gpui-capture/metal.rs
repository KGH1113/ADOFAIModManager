// Included only in the example's private copy of GPUI 0.2.2, next to MetalRenderer.
impl MetalRenderer {
    fn capture_offscreen(&mut self, scene: &Scene, viewport: Size<DevicePixels>) -> bool {
        let Some(output) = std::env::var_os("AMM_CAPTURE_PNG") else {
            return false;
        };
        let path = std::path::Path::new(&output);
        // Skip early layout passes. Only the example's final draw creates this file.
        if path.is_file() {
            self.capture_png(scene, viewport, path)
                .expect("Metal capture failed");
        }
        true
    }

    fn capture_png(
        &mut self,
        scene: &Scene,
        viewport: Size<DevicePixels>,
        path: &std::path::Path,
    ) -> Result<()> {
        let (width, height) = std::env::var("AMM_SIZE")?
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
            .ok_or_else(|| anyhow::anyhow!("Invalid AMM_SIZE"))?;
        let w = u32::try_from(i32::from(viewport.width))?;
        let h = u32::try_from(i32::from(viewport.height))?;
        anyhow::ensure!(
            (w, h) == (width, height) || (w, h) == (2 * width, 2 * height),
            "Unexpected Metal viewport {w}x{h} for {width}x{height}"
        );

        let desc = metal::TextureDescriptor::new();
        desc.set_width(w.into());
        desc.set_height(h.into());
        desc.set_pixel_format(metal::MTLPixelFormat::BGRA8Unorm);
        desc.set_usage(metal::MTLTextureUsage::RenderTarget);
        desc.set_storage_mode(metal::MTLStorageMode::Shared);
        let frame = self.device.new_texture(&desc);
        let mut instance = self.instance_buffer_pool.lock().acquire(&self.device);
        let command = self.draw_primitives(scene, &mut instance, &frame, viewport)?;
        command.commit();
        command.wait_until_completed();
        self.instance_buffer_pool.lock().release(instance);
        anyhow::ensure!(
            command.status() == metal::MTLCommandBufferStatus::Completed,
            "Metal did not complete the capture"
        );

        let mut rgba = image::RgbaImage::new(w, h);
        frame.get_bytes(
            rgba.as_mut_ptr().cast(),
            u64::from(w) * 4,
            metal::MTLRegion::new_2d(0, 0, w.into(), h.into()),
            0,
        );
        for pixel in rgba.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        let logical = if w == width {
            rgba
        } else {
            image::imageops::thumbnail(&rgba, width, height)
        };
        logical.save(path)?;
        Ok(())
    }
}
