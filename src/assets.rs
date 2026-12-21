//! Bounded local decoders, immutable surfaces, and per-owner replacement requests.
use crate::graphics::Image;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Unsupported,
    Limit,
    Cancelled,
    Io,
}
pub type Result<T> = std::result::Result<T, Error>;
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub encoded: usize,
    pub pixels: usize,
    pub scratch: usize,
}
impl Default for Budget {
    fn default() -> Self {
        Self {
            encoded: 8 << 20,
            pixels: 4_194_304,
            scratch: 1 << 20,
        }
    }
}
impl Budget {
    pub(crate) fn bytes(self, w: u32, h: u32) -> Result<usize> {
        if w == 0 || h == 0 {
            return Err(Error::Invalid);
        }
        let count = u64::from(w) * u64::from(h);
        if w > 16384 || h > 16384 || count > self.pixels.min(16_777_216) as u64 {
            return Err(Error::Limit);
        }
        Ok(count as usize * 4)
    }
}
#[cfg(feature = "image-decode")]
pub fn decode(data: &[u8], max_side: u32, budget: Budget) -> Result<Image> {
    use image::{ImageFormat, ImageReader, Limits};
    use std::io::Cursor;
    if data.len() > budget.encoded {
        return Err(Error::Limit);
    }
    let format = image::guess_format(data).map_err(|_| Error::Unsupported)?;
    if !matches!(format, ImageFormat::Jpeg | ImageFormat::Png) {
        return Err(Error::Unsupported);
    }
    let reader = || ImageReader::with_format(Cursor::new(data), format);
    let (w, h) = reader().into_dimensions().map_err(|_| Error::Invalid)?;
    let n = budget.bytes(w, h)?;
    if max_side == 0 {
        return Err(Error::Invalid);
    }
    let mut r = reader();
    let mut limits = Limits::default();
    limits.max_image_width = Some(w);
    limits.max_image_height = Some(h);
    limits.max_alloc = Some((n * 4 + budget.scratch.min(64 << 20)) as u64);
    r.limits(limits);
    let decoded = r.decode().map_err(|_| Error::Invalid)?;
    let reduced = if w.max(h) > max_side {
        decoded.thumbnail(max_side, max_side)
    } else {
        decoded
    };
    let (width, height) = (reduced.width(), reduced.height());
    let mut pixels = reduced.into_rgba8().into_raw();
    for v in pixels.as_chunks_mut::<4>().0 {
        v.swap(0, 2);
        let a = u16::from(v[3]);
        for c in &mut v[..3] {
            *c = ((u16::from(*c) * a + 127) / 255) as u8;
        }
    }
    Image::bgra(width, height, width * 4, pixels.into()).map_err(|_| Error::Invalid)
}
#[cfg(feature = "svg")]
pub fn svg(data: &[u8], w: u32, h: u32, budget: Budget) -> Result<Image> {
    use resvg::{tiny_skia, usvg};
    budget.bytes(w, h)?;
    if data.len() > budget.encoded.min(2 << 20) {
        return Err(Error::Limit);
    }
    let raw = std::str::from_utf8(data).map_err(|_| Error::Invalid)?;
    let doc = usvg::roxmltree::Document::parse_with_options(
        raw,
        usvg::roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 16384,
            ..Default::default()
        },
    )
    .map_err(|_| Error::Invalid)?;
    // Static icon subset. No network, filesystem, data URI, fonts, event handlers,
    // SVG filter buffers, CSS imports or recursively instantiated subtrees.
    for e in doc.descendants().filter(|n| n.is_element()) {
        if !matches!(
            e.tag_name().name(),
            "svg"
                | "path"
                | "g"
                | "defs"
                | "clipPath"
                | "circle"
                | "ellipse"
                | "polyline"
                | "polygon"
                | "line"
                | "rect"
                | "linearGradient"
                | "radialGradient"
                | "stop"
                | "title"
                | "desc"
        ) || e
            .attributes()
            .any(|a| a.name() == "href" || a.name().starts_with("on") || a.name() == "filter")
        {
            return Err(Error::Unsupported);
        }
    }
    let opts = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let tree = usvg::Tree::from_xmltree(&doc, &opts).map_err(|_| Error::Invalid)?;
    if tree.root().children().is_empty() || !tree.filters().is_empty() {
        return Err(Error::Invalid);
    }
    let size = tree.size();
    let s = (w as f32 / size.width()).min(h as f32 / size.height());
    if !s.is_finite() || s <= 0. {
        return Err(Error::Invalid);
    }
    let matrix = tiny_skia::Transform::from_row(
        s,
        0.,
        0.,
        s,
        (w as f32 - size.width() * s) * 0.5,
        (h as f32 - size.height() * s) * 0.5,
    );
    let mut pix = tiny_skia::Pixmap::new(w, h).ok_or(Error::Limit)?;
    resvg::render(&tree, matrix, &mut pix.as_mut());
    let mut bytes = pix.take();
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2)
    }
    Image::bgra(w, h, w * 4, bytes.into()).map_err(|_| Error::Invalid)
}
/// LRU of reconstructible resources. A caller retaining a clone retains the pixels.
pub struct ImageCache<K> {
    items: VecDeque<(K, Image)>,
    limit: usize,
    capacity: usize,
    used: usize,
}
impl<K: Eq> ImageCache<K> {
    pub fn new(capacity: usize, limit: usize) -> Self {
        Self {
            items: VecDeque::new(),
            limit,
            capacity,
            used: 0,
        }
    }
    pub fn bytes(&self) -> usize {
        self.used
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn get(&mut self, key: &K) -> Option<Image> {
        let i = self.items.iter().position(|(k, _)| k == key)?;
        let item = self.items.remove(i)?;
        let result = item.1.clone();
        self.items.push_back(item);
        Some(result)
    }
    pub fn insert(&mut self, key: K, img: Image) -> bool {
        let n = img.byte_len();
        if let Some(i) = self.items.iter().position(|(k, _)| *k == key) {
            self.used -= self.items.remove(i).unwrap().1.byte_len();
        }
        if n > self.limit || self.capacity == 0 {
            return false;
        }
        while self.items.len() >= self.capacity || self.used > self.limit - n {
            self.used -= self.items.pop_front().unwrap().1.byte_len();
        }
        self.items.push_back((key, img));
        self.used += n;
        true
    }
    pub fn clear(&mut self) {
        self.items.clear();
        self.used = 0;
    }
}
type Job = Box<dyn FnOnce() + Send>;
#[derive(Default)]
struct Pending {
    generation: u64,
    work: Option<Job>,
    result: Option<Result<Image>>,
    running: bool,
    closed: bool,
}
/// A replaceable one-slot queue. At most one worker and one pending decode per loader.
/// A running decoder finishes cooperatively; a cancelled result is never installed.
#[derive(Default)]
pub struct Loader {
    pending: Arc<Mutex<Pending>>,
}
impl Loader {
    pub fn submit(
        &mut self,
        job: impl FnOnce() -> Result<Image> + Send + 'static,
        wake: impl FnOnce() + Send + 'static,
    ) -> Result<()> {
        let mut state = self.pending.lock().unwrap();
        state.generation += 1;
        let token = state.generation;
        state.result = None;
        let weak = Arc::downgrade(&self.pending);
        state.work = Some(Box::new(move || {
            let result = job();
            if let Some(shared) = weak.upgrade() {
                let mut s = shared.lock().unwrap();
                if !s.closed && s.generation == token {
                    s.result = Some(result);
                    drop(s);
                    wake();
                }
            }
        }));
        if !state.running {
            let pending = self.pending.clone();
            state.running = true;
            if std::thread::Builder::new()
                .name("witchui-image".into())
                .spawn(move || {
                    loop {
                        let job = {
                            let mut s = pending.lock().unwrap();
                            match s.work.take() {
                                Some(job) => job,
                                None => {
                                    s.running = false;
                                    break;
                                }
                            }
                        };
                        job();
                    }
                })
                .is_err()
            {
                state.running = false;
                state.work = None;
                return Err(Error::Io);
            }
        }
        Ok(())
    }
    pub fn take(&self) -> Option<Result<Image>> {
        self.pending.lock().unwrap().result.take()
    }
    pub fn cancel(&mut self) {
        let mut s = self.pending.lock().unwrap();
        s.generation += 1;
        s.work = None;
        s.result = None;
    }
}
impl Drop for Loader {
    fn drop(&mut self) {
        self.cancel();
        self.pending.lock().unwrap().closed = true;
    }
}
