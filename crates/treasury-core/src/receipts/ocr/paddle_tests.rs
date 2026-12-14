use super::*;

fn png(img: &RgbImage) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

#[test]
fn blank_photo_has_no_lines() {
    let img = RgbImage::from_pixel(400, 600, image::Rgb([255, 255, 255]));
    let (lines, w, h) = recognize_with_size(&png(&img)).unwrap();
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!((w, h), (400, 600));
}

#[test]
fn unknown_format_and_image_error() {
    let e = recognize(b"isto nao e uma foto").unwrap_err();
    assert_eq!(e.code(), "invalid");
}

#[test]
fn dictionary_matches_the_model() {
    // 836 characters + blank + space = 838 recognition outputs.
    assert_eq!(charset().len(), 838);
    assert_eq!(charset()[1], "0");
    assert_eq!(charset()[837], " ");
}

/// Reads the photo from `TREASURY_OCR_SAMPLE` and shows the lines and the time:
/// `TREASURY_OCR_SAMPLE=photo.jpg cargo test --release -p treasury-core --lib paddle -- --ignored --nocapture`
#[test]
#[ignore]
fn sample_from_env() {
    let Ok(path) = std::env::var("TREASURY_OCR_SAMPLE") else {
        return;
    };
    let bytes = std::fs::read(&path).unwrap();
    for round in 0..2 {
        let t0 = std::time::Instant::now();
        let (lines, w, h) = recognize_with_size(&bytes).unwrap();
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!(
            "round {round}: {w}×{h}, {} lines in {ms:.0} ms",
            lines.len()
        );
        if round == 1 {
            for l in &lines {
                println!("{:.2} y={:.3} x={:.3}  {}", l.conf, l.y, l.x, l.text);
            }
        }
    }
}

/// Test bench (docs/ocr-receipts.md §9): reads the photos listed in `TREASURY_OCR_LIST`
/// (one path per line) and writes to `TREASURY_OCR_OUT` in the `vision_ocr` format
/// (`[{file, ms, width, height, lines}]`).
#[test]
#[ignore]
fn test_bench() {
    let (Ok(list), Ok(out)) = (
        std::env::var("TREASURY_OCR_LIST"),
        std::env::var("TREASURY_OCR_OUT"),
    ) else {
        return;
    };
    let mut res = Vec::new();
    for path in std::fs::read_to_string(list)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
    {
        let entry = match std::fs::read(path) {
            Ok(bytes) => {
                let t0 = std::time::Instant::now();
                match recognize_with_size(&bytes) {
                    Ok((lines, w, h)) => {
                        let ms = t0.elapsed().as_secs_f64() * 1000.0;
                        println!("{ms:7.0} ms  {w}×{h}  {:3} lines  {path}", lines.len());
                        serde_json::json!({"file": path, "ms": ms, "width": w, "height": h, "lines": lines})
                    }
                    Err(e) => serde_json::json!({"file": path, "error": e.to_string()}),
                }
            }
            Err(e) => serde_json::json!({"file": path, "error": e.to_string()}),
        };
        res.push(entry);
    }
    std::fs::write(out, serde_json::to_string(&res).unwrap()).unwrap();
}
