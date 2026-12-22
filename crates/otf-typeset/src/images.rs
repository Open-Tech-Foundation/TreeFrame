//! Decoding `img` sources through Pixels.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;

use otf_pixels::{EncodeOptions, Format, Image, ImageDescriptor, Orientation, PixelFormat};
use otf_typeset_tree::{Error, ImageSource, Limit, Node, NodePath, Segment, Tree};

use crate::{DecodedImage, Resources};

/// Decodes every `img` in `tree`, by its index among the tree's elements in
/// document order. Each key decodes once however often it is used. Errors
/// name the `img`; with `problems`, each is kept there and decoding goes on,
/// until the pixel limit stops it.
pub(crate) fn decode(
    tree: &Tree,
    resources: &Resources,
    max_pixels: u64,
    mut problems: Option<&mut Vec<Error>>,
) -> Result<HashMap<usize, DecodedImage>, Error> {
    let mut out = HashMap::new();
    let mut by_key: HashMap<&str, DecodedImage> = HashMap::new();
    let mut total: u64 = 0;
    let mut index = 0usize;
    // Pre-order, as styles and layout count elements, with each node's path.
    struct Frame<'t> {
        children: &'t [Node],
        next: usize,
        counts: HashMap<&'static str, usize>,
    }
    let root = tree.root();
    let mut path = NodePath::new();
    path.push(Segment::root(root.name()).with_id(root.id()));
    let mut stack: Vec<Frame<'_>> = Vec::new();
    let mut node = Some(root);
    loop {
        if let Some(current) = node.take() {
            match current {
                Node::Text(_) => {}
                Node::Element(element) => {
                    index += 1;
                    stack.push(Frame {
                        children: &element.children,
                        next: 0,
                        counts: HashMap::new(),
                    });
                    // Its children push their own segments.
                }
                Node::Image(image) => {
                    let result = match &image.src {
                        ImageSource::Key(key) => match by_key.get(key.as_str()) {
                            Some(d) => Ok(d.clone()),
                            None => resources
                                .image(key)
                                .ok_or_else(|| {
                                    Error::invalid(format!(
                                        "image \"{key}\": no image has this key"
                                    ))
                                    .with_subject(key.as_str())
                                })
                                .and_then(|data| {
                                    decode_one(data, &mut total, max_pixels)
                                        .map_err(|e| prefix(e, &format!("image \"{key}\"")))
                                })
                                .inspect(|d| {
                                    by_key.insert(key.as_str(), d.clone());
                                }),
                        },
                        ImageSource::Bytes(bytes) => decode_one(bytes, &mut total, max_pixels)
                            .map_err(|e| prefix(e, "image")),
                    };
                    match result {
                        Ok(decoded) => {
                            out.insert(index, decoded);
                        }
                        Err(e) => {
                            let e = e.at(&path);
                            let stop = e.code() == otf_typeset_tree::ErrorCode::Limit;
                            match problems.as_deref_mut() {
                                Some(problems) => {
                                    problems.push(e);
                                    if stop {
                                        return Ok(out);
                                    }
                                }
                                None => return Err(e),
                            }
                        }
                    }
                    index += 1;
                }
                Node::Vector(_) => index += 1,
            }
            if !matches!(current, Node::Element(_)) {
                path.pop();
            }
        }
        let Some(frame) = stack.last_mut() else {
            break;
        };
        let Some(child) = frame.children.get(frame.next) else {
            stack.pop();
            path.pop();
            continue;
        };
        frame.next += 1;
        let count = frame.counts.entry(child.name()).or_insert(0);
        *count += 1;
        path.push(Segment::child(child.name(), *count).with_id(child.id()));
        node = Some(child);
    }
    Ok(out)
}

fn prefix(e: Error, what: &str) -> Error {
    if e.code() == otf_typeset_tree::ErrorCode::Limit {
        e
    } else {
        Error::new(e.code(), format!("{what}: {}", e.message()))
    }
}

fn decode_one(data: &[u8], total: &mut u64, max_pixels: u64) -> Result<DecodedImage, Error> {
    let image = Image::from_stream(Cursor::new(data.to_vec()))
        .map_err(|e| Error::invalid(e.to_string()))?;
    let as_stored = image.source_metadata().is_some_and(|m| {
        matches!(m.format, Format::Png | Format::Jpeg) && m.orientation == Orientation::Normal
    });
    let descriptor = image
        .descriptor()
        .map_err(|e| Error::invalid(e.to_string()))?;
    let pixels = u64::from(descriptor.width) * u64::from(descriptor.height);
    *total = total.saturating_add(pixels);
    if *total > max_pixels {
        return Err(Error::limit_exceeded(
            Limit::ImagePixels,
            usize::try_from(max_pixels).unwrap_or(usize::MAX),
        ));
    }
    let image = image
        .first_frame()
        .to_srgb()
        .to_pixel_format(PixelFormat::Rgba8);
    let (width, height) = image
        .descriptor()
        .map(|d| (d.width, d.height))
        .map_err(|e| Error::invalid(e.to_string()))?;
    let mut pixels = image
        .output(Format::Raw, EncodeOptions::default())
        .bytes()
        .map_err(|e| Error::invalid(e.to_string()))?;
    premultiply(&mut pixels);
    Ok(DecodedImage {
        width,
        height,
        pixels: pixels.into(),
        file: as_stored.then(|| Arc::from(data)),
        source: Arc::from(data),
    })
}

/// Multiplies straight RGBA8 by its alpha, in encoded values: the form an
/// sRGB scene's images and 8-bit targets take (2D-Engine D-100), and not
/// the linear-light one Pixels converts to.
fn premultiply(rgba: &mut [u8]) {
    for [r, g, b, a] in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(*a);
        for v in [r, g, b] {
            *v = ((u32::from(*v) * alpha + 127) / 255) as u8;
        }
    }
}

/// An image from pixels an sRGB scene rendered to, or [`premultiply`] made:
/// packed RGBA8 rows, given straight alpha again.
pub(crate) fn from_premultiplied(
    width: u32,
    height: u32,
    pixels: &[u8],
) -> otf_pixels::Result<Image> {
    let mut straight = pixels.to_vec();
    for [r, g, b, a] in straight.as_chunks_mut::<4>().0 {
        let alpha = u32::from(*a);
        for v in [r, g, b] {
            *v = (u32::from(*v) * 255 + alpha / 2)
                .checked_div(alpha)
                .map_or(0, |v| v.min(255) as u8);
        }
    }
    Image::from_raw(
        ImageDescriptor::new(width, height, PixelFormat::Rgba8)?,
        straight,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_multiplies_encoded_values_and_divides_back() {
        let mut p = vec![
            255, 255, 255, 128, 200, 100, 0, 255, 90, 90, 90, 0, 255, 0, 255, 51,
        ];
        premultiply(&mut p);
        assert_eq!(
            p,
            [
                128, 128, 128, 128, 200, 100, 0, 255, 0, 0, 0, 0, 51, 0, 51, 51
            ]
        );
        let straight = from_premultiplied(4, 1, &p)
            .unwrap()
            .output(Format::Raw, EncodeOptions::default())
            .bytes()
            .unwrap();
        assert_eq!(
            straight,
            [
                255, 255, 255, 128, 200, 100, 0, 255, 0, 0, 0, 0, 255, 0, 255, 51
            ]
        );
    }
}
