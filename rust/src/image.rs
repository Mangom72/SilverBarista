//! 이미지 비교와 크기 조절. 파이썬 버전이 쓰던 OpenCV와 같은 값이 나오게 만들었다
//! (matchTemplate TM_CCOEFF_NORMED, resize INTER_AREA).

use std::ops::Range;

/// 채널이 섞여 있는 8비트 이미지. 색은 B, G, R 순서다.
#[derive(Clone, Debug, PartialEq)]
pub struct Img {
    pub w: usize,
    pub h: usize,
    pub ch: usize,
    pub data: Vec<u8>,
}

impl Img {
    pub fn new(w: usize, h: usize, ch: usize, data: Vec<u8>) -> Self {
        assert_eq!(data.len(), w * h * ch);
        Img { w, h, ch, data }
    }

    pub fn filled(w: usize, h: usize, ch: usize, value: u8) -> Self {
        Img { w, h, ch, data: vec![value; w * h * ch] }
    }

    pub fn px(&self, x: usize, y: usize) -> &[u8] {
        let i = (y * self.w + x) * self.ch;
        &self.data[i..i + self.ch]
    }

    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Img {
        let mut data = Vec::with_capacity(w * h * self.ch);
        for row in y..y + h {
            let i = (row * self.w + x) * self.ch;
            data.extend_from_slice(&self.data[i..i + w * self.ch]);
        }
        Img { w, h, ch: self.ch, data }
    }

    /// 픽셀마다 한 값으로 줄인 흑백 이미지.
    pub fn map(&self, f: impl Fn(&[u8]) -> u8) -> Img {
        Img { w: self.w, h: self.h, ch: 1, data: self.data.chunks_exact(self.ch).map(f).collect() }
    }

    /// 흰 글자만 남는 최소 채널.
    pub fn min(&self) -> Img {
        self.map(|p| p.iter().copied().min().unwrap_or(0))
    }

    pub fn channel(&self, c: usize) -> Img {
        self.map(|p| p[c])
    }

    pub fn decode(bytes: &[u8]) -> Img {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().expect("png");
        let mut raw = vec![0; reader.output_buffer_size().expect("png size")];
        let info = reader.next_frame(&mut raw).expect("png frame");
        let step = info.color_type.samples();
        let data = raw[..info.buffer_size()]
            .chunks_exact(step)
            .flat_map(|p| if step < 3 { [p[0]; 3] } else { [p[2], p[1], p[0]] })
            .collect();
        Img::new(info.width as usize, info.height as usize, 3, data)
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut encoder = png::Encoder::new(file, self.w as u32, self.h as u32);
        encoder.set_color(png::ColorType::Rgb);
        let rgb: Vec<u8> = self.data.chunks_exact(self.ch).flat_map(|p| [p[self.ch - 1], p[self.ch / 2], p[0]]).collect();
        encoder.write_header().and_then(|mut w| w.write_image_data(&rgb)).map_err(std::io::Error::other)
    }
}

/// 한 축의 (원본 위치, 비율) 목록.
type Axis = Vec<Vec<(usize, f32)>>;

/// 줄일 때: 겹치는 넓이만큼 섞는다.
fn area_axis(src: usize, dst: usize, scale: f64) -> Axis {
    (0..dst)
        .map(|d| {
            let (from, to) = (d as f64 * scale, (d as f64 + 1.0) * scale);
            let cell = scale.min(src as f64 - from);
            let last = (to.floor() as usize).min(src - 1);
            let first = (from.ceil() as usize).min(last);
            let mut out = Vec::new();
            if first as f64 - from > 1e-3 {
                out.push((first - 1, ((first as f64 - from) / cell) as f32));
            }
            out.extend((first..last).map(|s| (s, (1.0 / cell) as f32)));
            if to - last as f64 > 1e-3 {
                out.push((last, ((to - last as f64).min(1.0).min(cell) / cell) as f32));
            }
            out
        })
        .collect()
}

/// 늘릴 때: OpenCV의 INTER_AREA는 경계에서만 두 픽셀을 섞는다.
fn grow_axis(src: usize, dst: usize, scale: f64) -> Axis {
    (0..dst)
        .map(|d| {
            let s = (d as f64 * scale).floor();
            let f = (d as f64 + 1.0) - (s + 1.0) / scale;
            let f = if f <= 0.0 { 0.0 } else { f - f.floor() };
            let s = s as usize;
            if s + 1 >= src { vec![(src - 1, 1.0)] } else { vec![(s, 1.0 - f as f32), (s + 1, f as f32)] }
        })
        .collect()
}

pub fn resize(img: &Img, w: usize, h: usize) -> Img {
    resize_by(img, w, h, img.w as f64 / w as f64, img.h as f64 / h as f64)
}

/// scale 은 원본 픽셀 수 / 결과 픽셀 수.
pub fn resize_by(img: &Img, w: usize, h: usize, sx: f64, sy: f64) -> Img {
    if (img.w, img.h) == (w, h) {
        return img.clone();
    }
    let axis = if sx >= 1.0 && sy >= 1.0 { area_axis } else { grow_axis };
    let (xs, ys) = (axis(img.w, w, sx), axis(img.h, h, sy));
    let (ch, stride) = (img.ch, img.w * img.ch);
    let mut data = Vec::with_capacity(w * h * ch);
    // 세로를 먼저 섞는다. 한 줄을 통째로 더하는 일이라 컴파일러가 여러 값을 한꺼번에 계산한다.
    let mut line = vec![0f32; stride];
    for parts in &ys {
        line.fill(0.0);
        for &(s, k) in parts {
            for (a, b) in line.iter_mut().zip(&img.data[s * stride..(s + 1) * stride]) {
                *a += f32::from(*b) * k;
            }
        }
        for parts in &xs {
            let mut sum = [0f32; 3];
            for &(s, k) in parts {
                for (a, b) in sum.iter_mut().zip(&line[s * ch..(s + 1) * ch]) {
                    *a += b * k;
                }
            }
            data.extend(sum[..ch].iter().map(|v| v.round_ties_even() as u8));
        }
    }
    Img::new(w, h, ch, data)
}

/// 찾을 그림. 비교에 쓰는 값을 미리 계산해 둔다.
pub struct Template {
    pub w: usize,
    pub h: usize,
    ch: usize,
    data: Vec<i16>,
    sum: [f64; 3],
    norm: f64,
}

impl Template {
    pub fn new(img: &Img) -> Self {
        assert!(img.data.len() < 33_000);            // 곱의 합이 i32에 들어가는 크기
        let n = (img.w * img.h) as f64;
        let mut sum = [0.0; 3];
        let mut square = 0.0;
        for p in img.data.chunks_exact(img.ch) {
            for (c, &x) in p.iter().enumerate() {
                sum[c] += f64::from(x);
                square += f64::from(x) * f64::from(x);
            }
        }
        let norm = (square - sum.iter().map(|s| s * s / n).sum::<f64>()).max(0.0).sqrt();
        Template { w: img.w, h: img.h, ch: img.ch, data: img.data.iter().map(|&x| i16::from(x)).collect(), sum, norm }
    }
}

/// 비교할 화면. 여러 그림과 비교할 때 누적합을 한 번만 만든다.
pub struct Scene {
    w: usize,
    h: usize,
    ch: usize,
    data: Vec<i16>,
    sums: Vec<[u32; 3]>,
    squares: Vec<u64>,
}

impl Scene {
    pub fn new(img: &Img) -> Self {
        let line = img.w + 1;
        let mut sums = vec![[0u32; 3]; line * (img.h + 1)];
        let mut squares = vec![0u64; line * (img.h + 1)];
        for y in 0..img.h {
            let (mut row, mut square) = ([0u32; 3], 0u64);
            for x in 0..img.w {
                for (c, &v) in img.px(x, y).iter().enumerate() {
                    row[c] += u32::from(v);
                    square += u64::from(v) * u64::from(v);
                }
                let (here, above) = ((y + 1) * line + x + 1, y * line + x + 1);
                for c in 0..3 {
                    sums[here][c] = sums[above][c] + row[c];
                }
                squares[here] = squares[above] + square;
            }
        }
        Scene { w: img.w, h: img.h, ch: img.ch, data: img.data.iter().map(|&x| i16::from(x)).collect(), sums, squares }
    }

    /// 가장 닮은 곳의 (점수, x, y). 점수는 1이 완전히 같음.
    pub fn find(&self, t: &Template) -> (f64, usize, usize) {
        self.search(t, 0..usize::MAX, 0..usize::MAX, 1)
    }

    /// find 와 같지만 한 칸씩 건너뛰며 훑고 가장 닮은 곳 둘레만 자세히 본다. 큰 그림에 쓴다
    /// (1픽셀 어긋나도 점수가 조금만 떨어지는 그림이어야 한다).
    pub fn find_fast(&self, t: &Template) -> (f64, usize, usize) {
        let (_, x, y) = self.search(t, 0..usize::MAX, 0..usize::MAX, 2);
        self.search(t, x.saturating_sub(1)..x + 2, y.saturating_sub(1)..y + 2, 1)
    }

    fn search(&self, t: &Template, xs: Range<usize>, ys: Range<usize>, step: usize) -> (f64, usize, usize) {
        assert_eq!(self.ch, t.ch);
        if t.w > self.w || t.h > self.h {
            return (-1.0, 0, 0);
        }
        let (n, line) = ((t.w * t.h) as f64, self.w + 1);
        let mut best = (f64::NEG_INFINITY, 0, 0);
        for y in (ys.start..ys.end.min(self.h - t.h + 1)).step_by(step) {
            for x in (xs.start..xs.end.min(self.w - t.w + 1)).step_by(step) {
                let at = [y * line + x, y * line + x + t.w, (y + t.h) * line + x, (y + t.h) * line + x + t.w];
                let (mut spread, mut cross) = ((self.squares[at[3]] + self.squares[at[0]] - self.squares[at[1]] - self.squares[at[2]]) as f64, 0.0);
                let total = spread;
                for c in 0..self.ch {
                    let s = self.sums[at[3]][c].wrapping_add(self.sums[at[0]][c]).wrapping_sub(self.sums[at[1]][c]).wrapping_sub(self.sums[at[2]][c]);
                    let s = f64::from(s);
                    spread -= s * s / n;
                    cross -= s * t.sum[c] / n;
                }
                cross += f64::from(product(&self.data, self.w * self.ch, (y * self.w + x) * self.ch, &t.data, t.w * t.ch));
                let flat = spread <= (10.0 * f64::from(f32::EPSILON) * total).min(0.5);
                let size = if flat { 0.0 } else { spread.sqrt() * t.norm };
                let score = if cross.abs() < size {
                    cross / size
                } else if cross.abs() < size * 1.125 {
                    cross.signum()
                } else {
                    0.0
                };
                if score > best.0 {
                    best = (score, x, y);
                }
            }
        }
        best
    }

    pub fn score(&self, t: &Template) -> f64 {
        self.find(t).0
    }
}

/// 화면의 한 자리와 그림을 곱해 더한 값.
fn product(scene: &[i16], stride: usize, start: usize, t: &[i16], width: usize) -> i32 {
    let rows = t.len() / width;
    assert!(start + (rows - 1) * stride + width <= scene.len());
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        // SAFETY: AVX2를 확인했고, 위에서 마지막 줄까지 범위를 확인했다.
        return unsafe { product_avx2(scene, stride, start, t, width) };
    }
    t.chunks_exact(width)
        .enumerate()
        .map(|(r, row)| {
            let from = start + r * stride;
            row.iter().zip(&scene[from..from + width]).map(|(&a, &b)| i32::from(a) * i32::from(b)).sum::<i32>()
        })
        .sum()
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn product_avx2(scene: &[i16], stride: usize, start: usize, t: &[i16], width: usize) -> i32 {
    use std::arch::x86_64::*;
    unsafe {
        let (mut a, mut b, mut rest) = (_mm256_setzero_si256(), _mm256_setzero_si256(), 0i32);
        for r in 0..t.len() / width {
            let (p, q) = (scene.as_ptr().add(start + r * stride), t.as_ptr().add(r * width));
            let mut i = 0;
            while i + 32 <= width {
                a = _mm256_add_epi32(a, _mm256_madd_epi16(_mm256_loadu_si256(p.add(i).cast()), _mm256_loadu_si256(q.add(i).cast())));
                b = _mm256_add_epi32(b, _mm256_madd_epi16(_mm256_loadu_si256(p.add(i + 16).cast()), _mm256_loadu_si256(q.add(i + 16).cast())));
                i += 32;
            }
            if i + 16 <= width {
                a = _mm256_add_epi32(a, _mm256_madd_epi16(_mm256_loadu_si256(p.add(i).cast()), _mm256_loadu_si256(q.add(i).cast())));
                i += 16;
            }
            while i < width {
                rest += i32::from(*p.add(i)) * i32::from(*q.add(i));
                i += 1;
            }
        }
        let mut parts = [0i32; 8];
        _mm256_storeu_si256(parts.as_mut_ptr().cast(), _mm256_add_epi32(a, b));
        rest + parts.iter().sum::<i32>()
    }
}
