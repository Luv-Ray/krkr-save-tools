use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::ZlibEncoder;
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage:");
        eprintln!(
            "  {} dump <input.ksd> [output.txt]  - 解析存档为文本",
            args[0]
        );
        eprintln!(
            "  {} pack <input.txt> [output.ksd]   - 打包文本为存档",
            args[0]
        );
        std::process::exit(1);
    }

    match args[1].as_str() {
        "dump" => {
            let input = &args[2];
            let output = if args.len() > 3 {
                args[3].clone()
            } else {
                Path::new(input)
                    .with_extension("txt")
                    .to_string_lossy()
                    .into_owned()
            };
            dump(input, &output);
        }
        "pack" => {
            let input = &args[2];
            let output = if args.len() > 3 {
                args[3].clone()
            } else {
                Path::new(input)
                    .with_extension("ksd")
                    .to_string_lossy()
                    .into_owned()
            };
            pack(input, &output);
        }
        _ => {
            eprintln!("Unknown command: {}", args[1]);
            std::process::exit(1);
        }
    }
}

fn dump(input: &str, output: &str) {
    let data = fs::read(input).expect("Failed to read input file");

    // Header: FE FE <mode> FF FE
    if data.len() < 5 || data[0] != 0xFE || data[1] != 0xFE {
        eprintln!("Invalid file: bad magic bytes");
        std::process::exit(1);
    }
    if data[3] != 0xFF || data[4] != 0xFE {
        eprintln!("Invalid file: bad BOM");
        std::process::exit(1);
    }

    let mode = data[2];
    let mut pos = 5;

    let utf16_bytes = match mode {
        0 => descramble_mode0(&data[pos..]),
        1 => descramble_mode1(&data[pos..]),
        2 => decompress(&data, &mut pos),
        _ => {
            eprintln!("Unsupported scrambling mode: {mode}");
            std::process::exit(1);
        }
    };

    let text = String::from_utf16_lossy(
        &utf16_bytes
            .chunks(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect::<Vec<_>>(),
    );

    fs::write(output, &text).expect("Failed to write output file");
    println!(
        "Dumped to {output} (mode={mode}, {} bytes text)",
        text.len()
    );
}

fn pack(input: &str, output: &str) {
    let text = fs::read_to_string(input).expect("Failed to read input file");
    let utf16: Vec<u8> = text.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();

    let mut out = Vec::new();
    // Header
    out.extend_from_slice(&[0xFE, 0xFE]);
    out.push(2); // mode 2 = compress
    out.extend_from_slice(&[0xFF, 0xFE]); // BOM

    // Placeholder for compressed_length (8 bytes)
    let compressed_len_pos = out.len();
    out.extend_from_slice(&[0u8; 8]);

    // Uncompressed length
    out.extend_from_slice(&(utf16.len() as i64).to_le_bytes());

    // Zlib compress
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&utf16).expect("Compression failed");
    let compressed = encoder.finish().expect("Compression failed");

    // Fill in compressed_length (includes 2-byte zlib header)
    out[compressed_len_pos..compressed_len_pos + 8]
        .copy_from_slice(&(compressed.len() as i64).to_le_bytes());

    out.extend_from_slice(&compressed);

    fs::write(output, &out).expect("Failed to write output file");
    println!("Packed to {output} ({} bytes)", out.len());
}

fn descramble_mode0(data: &[u8]) -> Vec<u8> {
    let mut data = data.to_vec();
    let mut i = 0;
    while i + 1 < data.len() {
        if data[i + 1] == 0 && data[i] < 0x20 {
            i += 2;
            continue;
        }
        data[i + 1] ^= data[i] & 0xFE;
        data[i] ^= 1;
        i += 2;
    }
    data
}

fn descramble_mode1(data: &[u8]) -> Vec<u8> {
    let mut data = data.to_vec();
    let mut i = 0;
    while i + 1 < data.len() {
        let c = u16::from_le_bytes([data[i], data[i + 1]]);
        let c = ((c & 0xAAAA) >> 1) | ((c & 0x5555) << 1);
        let bytes = c.to_le_bytes();
        data[i] = bytes[0];
        data[i + 1] = bytes[1];
        i += 2;
    }
    data
}

fn decompress(data: &[u8], pos: &mut usize) -> Vec<u8> {
    let compressed_len = i64::from_le_bytes(data[*pos..*pos + 8].try_into().unwrap()) as usize;
    *pos += 8;
    let uncompressed_len = i64::from_le_bytes(data[*pos..*pos + 8].try_into().unwrap()) as usize;
    *pos += 8;

    // Skip zlib header (2 bytes: 78 9c), then raw deflate data
    // compressed_len includes the 2-byte zlib header
    let deflate_data = &data[*pos + 2..*pos + compressed_len];

    let mut decoder = DeflateDecoder::new(deflate_data);
    let mut decompressed = Vec::with_capacity(uncompressed_len);
    decoder
        .read_to_end(&mut decompressed)
        .expect("Decompression failed");

    decompressed
}
