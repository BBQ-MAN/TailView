//! M9c 시험용 AVIF 컨테이너 조립기: 상자(ISOBMFF)를 바이트로 직접 쓴다. AV1 자료는 `testvec_avif.rs`의 실제 인코드 결과를 넣거나,
//! 적대적 시험에서는 가짜 바이트를 넣는다(저장소에 파일을 두지 않는다).
#![cfg(feature = "avif")]

/// 일반 상자: 길이(4) + 종류(4) + 내용.
pub fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = u32::try_from(body.len() + 8)
        .unwrap_or(u32::MAX)
        .to_be_bytes()
        .to_vec();
    v.extend_from_slice(kind);
    v.extend_from_slice(body);
    v
}

/// FullBox: 버전(1) + 플래그(3)을 내용 앞에 붙인다.
pub fn fullbox(kind: &[u8; 4], version: u8, body: &[u8]) -> Vec<u8> {
    let mut b = vec![version, 0, 0, 0];
    b.extend_from_slice(body);
    bx(kind, &b)
}

pub fn irot(angle: u8) -> Vec<u8> {
    bx(b"irot", &[angle])
}

pub fn imir(axis: u8) -> Vec<u8> {
    bx(b"imir", &[axis])
}

/// `colr` nclx: 원색·전달 함수·행렬 계수·전체 범위.
pub fn colr_nclx(primaries: u16, transfer: u16, matrix: u16) -> Vec<u8> {
    let mut b = b"nclx".to_vec();
    for v in [primaries, transfer, matrix] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.push(0x80);
    bx(b"colr", &b)
}

/// `colr` prof: ICC 프로파일 바이트.
pub fn colr_icc(icc: &[u8]) -> Vec<u8> {
    let mut b = b"prof".to_vec();
    b.extend_from_slice(icc);
    bx(b"colr", &b)
}

#[derive(Clone)]
pub struct AvifSpec {
    pub major: [u8; 4],
    pub compat: Vec<[u8; 4]>,
    /// `ispe`가 선언하는 크기(None이면 상자를 넣지 않는다).
    pub size: Option<(u32, u32)>,
    pub item_type: [u8; 4],
    pub payload: Vec<u8>,
    /// `av1C`의 비트 깊이(8·10·12)와 단색 표지.
    pub depth: u8,
    pub mono: bool,
    /// `ispe`·`av1C` 뒤에 붙는 속성 상자들(순서대로 항목 1에 연결된다).
    pub props: Vec<Vec<u8>>,
    /// 주 항목의 둘째 extent 자료(`mdat`에서 `payload` 바로 뒤). 비면 extent는 하나.
    pub second_extent: Vec<u8>,
    /// 알파 보조 항목(항목 2, `auxC` 알파)의 자료.
    pub alpha: Option<Vec<u8>>,
}

impl AvifSpec {
    pub fn new(w: u32, h: u32, payload: &[u8]) -> Self {
        Self {
            major: *b"avif",
            compat: vec![*b"mif1", *b"miaf"],
            size: Some((w, h)),
            item_type: *b"av01",
            payload: payload.to_vec(),
            depth: 8,
            mono: false,
            props: Vec::new(),
            second_extent: Vec::new(),
            alpha: None,
        }
    }

    pub fn with_props(mut self, props: Vec<Vec<u8>>) -> Self {
        self.props = props;
        self
    }

    fn av1c(&self) -> Vec<u8> {
        let hbd = u8::from(self.depth > 8);
        let twelve = u8::from(self.depth > 10);
        let b2 = (hbd << 6) | (twelve << 5) | (u8::from(self.mono) << 4);
        bx(b"av1C", &[0x81, 0x3F, b2, 0])
    }

    fn ftyp(&self) -> Vec<u8> {
        let mut b = self.major.to_vec();
        b.extend_from_slice(&[0; 4]);
        for c in &self.compat {
            b.extend_from_slice(c);
        }
        bx(b"ftyp", &b)
    }

    fn iprp(&self) -> Vec<u8> {
        let mut ipco = Vec::new();
        let mut count = 0u8;
        if let Some((w, h)) = self.size {
            let mut b = w.to_be_bytes().to_vec();
            b.extend_from_slice(&h.to_be_bytes());
            ipco.extend(fullbox(b"ispe", 0, &b));
            count += 1;
        }
        ipco.extend(self.av1c());
        count += 1;
        for p in &self.props {
            ipco.extend_from_slice(p);
            count += 1;
        }
        // 항목 1에 속성 1..=count를 순서대로 연결한다.
        let mut entries = vec![0, 1, count];
        entries.extend((1..=count).map(|i| 0x80 | i));
        let mut n_items = 1u32;
        if self.alpha.is_some() {
            // 항목 2: 새 속성 ispe(없으면 생략)·av1C·auxC.
            let mut b = [0u8; 8].to_vec();
            b.splice(0..4, 16u32.to_be_bytes());
            b.splice(4..8, 8u32.to_be_bytes());
            ipco.extend(fullbox(b"ispe", 0, &b));
            ipco.extend(self.av1c());
            ipco.extend(fullbox(
                b"auxC",
                0,
                b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha\0",
            ));
            entries.extend_from_slice(&[
                0,
                2,
                3,
                0x80 | (count + 1),
                0x80 | (count + 2),
                0x80 | (count + 3),
            ]);
            n_items = 2;
        }
        let mut ipma = n_items.to_be_bytes().to_vec();
        ipma.extend(entries);
        let mut out = bx(b"ipco", &ipco);
        out.extend(fullbox(b"ipma", 0, &ipma));
        bx(b"iprp", &out)
    }

    /// 파일 전체. `mdat` 위치는 `meta` 길이로 정해지므로 두 번 조립한다(iloc 필드 폭이 고정이라 길이가 같다).
    pub fn build(&self) -> Vec<u8> {
        let meta = |offset: u32| {
            let mut m = Vec::new();
            m.extend(fullbox(
                b"hdlr",
                0,
                b"\0\0\0\0pict\0\0\0\0\0\0\0\0\0\0\0\0\0",
            ));
            m.extend(fullbox(b"pitm", 0, &1u16.to_be_bytes()));
            let len = |v: &[u8]| u32::try_from(v.len()).unwrap_or(u32::MAX).to_be_bytes();
            let first_len = len(&self.payload);
            let mut data_at = offset;
            let mut iloc = vec![0x44, 0x00, 0, if self.alpha.is_some() { 2 } else { 1 }];
            let two = !self.second_extent.is_empty();
            iloc.extend_from_slice(&[0, 1, 0, 0, 0, if two { 2 } else { 1 }]);
            iloc.extend_from_slice(&data_at.to_be_bytes());
            iloc.extend_from_slice(&first_len);
            data_at = data_at.saturating_add(u32::from_be_bytes(first_len));
            if two {
                iloc.extend_from_slice(&data_at.to_be_bytes());
                iloc.extend_from_slice(&len(&self.second_extent));
                data_at = data_at.saturating_add(u32::from_be_bytes(len(&self.second_extent)));
            }
            if let Some(a) = &self.alpha {
                iloc.extend_from_slice(&[0, 2, 0, 0, 0, 1]);
                iloc.extend_from_slice(&data_at.to_be_bytes());
                iloc.extend_from_slice(&len(a));
            }
            m.extend(fullbox(b"iloc", 0, &iloc));
            let infe = |id: u8| {
                let mut infe = vec![0, id, 0, 0];
                infe.extend_from_slice(&self.item_type);
                infe.push(0);
                fullbox(b"infe", 2, &infe)
            };
            let mut iinf = vec![0, if self.alpha.is_some() { 2 } else { 1 }];
            iinf.extend(infe(1));
            if self.alpha.is_some() {
                iinf.extend(infe(2));
            }
            m.extend(fullbox(b"iinf", 0, &iinf));
            m.extend(self.iprp());
            fullbox(b"meta", 0, &m)
        };
        let ftyp = self.ftyp();
        let off = u32::try_from(ftyp.len() + meta(0).len() + 8).unwrap_or(u32::MAX);
        let mut f = ftyp;
        f.extend(meta(off));
        let mut mdat = self.payload.clone();
        mdat.extend_from_slice(&self.second_extent);
        mdat.extend_from_slice(self.alpha.as_deref().unwrap_or_default());
        f.extend(bx(b"mdat", &mdat));
        f
    }
}
