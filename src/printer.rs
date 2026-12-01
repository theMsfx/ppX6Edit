//! Native BLE driver for the Mafiti Portable Printer X6 ("cat printer" protocol).
//! Talks to the printer's AE30 service: commands go to characteristic AE01
//! (write-without-response).

use crate::render::{Bitmap, PAPER_WIDTH};
use btleplug::api::{Central, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Manager, Peripheral};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// Advertised name used to find the printer when no Bluetooth address is configured.
const PRINTER_NAME_PREFIX: &str = "X6";
const CHAR_WRITE: &str = "0000ae01-0000-1000-8000-00805f9b34fb";

#[derive(Clone, Debug)]
pub struct PrintSettings {
    /// Darkness 1 (light) .. 10 (darkest)
    pub energy: u8,
    pub copies: u32,
    /// Paper feed after each copy, in dots
    pub feed: u16,
    /// Bluetooth address of the printer. Empty = find a printer advertising as "X6".
    pub address: String,
}

#[derive(Clone, Debug)]
pub enum PrintMsg {
    Status(String),
    /// 0.0 ..= 1.0 over all copies
    Progress(f32),
    Done(String),
    Failed(String),
}

fn crc8(data: &[u8]) -> u8 {
    let mut c: u8 = 0;
    for &b in data {
        c ^= b;
        for _ in 0..8 {
            c = if c & 0x80 != 0 {
                (c << 1) ^ 0x07
            } else {
                c << 1
            };
        }
    }
    c
}

fn packet(cmd: u8, data: &[u8]) -> Vec<u8> {
    let mut p = vec![
        0x51,
        0x78,
        cmd,
        0x00,
        (data.len() & 0xFF) as u8,
        (data.len() >> 8) as u8,
    ];
    p.extend_from_slice(data);
    p.push(crc8(data));
    p.push(0xFF);
    p
}

/// One 48-byte line per bitmap row; LSB = leftmost dot, 1 = black.
fn bitmap_rows(img: &Bitmap) -> Vec<[u8; PAPER_WIDTH / 8]> {
    (0..img.height())
        .map(|y| {
            let mut row = [0u8; PAPER_WIDTH / 8];
            for x in 0..PAPER_WIDTH.min(img.width() as usize) {
                if img.get_pixel(x as u32, y).0[0] == 0 {
                    row[x / 8] |= 1 << (x % 8);
                }
            }
            row
        })
        .collect()
}

async fn send(
    p: &Peripheral,
    c: &btleplug::api::Characteristic,
    data: &[u8],
) -> Result<(), String> {
    for part in data.chunks(100) {
        p.write(c, part, WriteType::WithoutResponse)
            .await
            .map_err(|e| format!("Bluetooth write failed: {e}"))?;
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    Ok(())
}

async fn find_printer(
    adapter: &btleplug::platform::Adapter,
    address: &str,
) -> Result<Peripheral, String> {
    let wanted = address.trim();
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        let peripherals = adapter.peripherals().await.map_err(|e| e.to_string())?;
        for p in peripherals {
            let matches = if wanted.is_empty() {
                // No address configured: look for a device advertising as "X6...".
                match p.properties().await {
                    Ok(Some(props)) => props.local_name.as_deref().is_some_and(|n| {
                        n.trim()
                            .to_ascii_uppercase()
                            .starts_with(PRINTER_NAME_PREFIX)
                    }),
                    _ => false,
                }
            } else {
                p.address().to_string().eq_ignore_ascii_case(wanted)
            };
            if matches {
                return Ok(p);
            }
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    Err(if wanted.is_empty() {
        "No printer named \"X6\" found. Switch it on, or enter its Bluetooth address under Printer."
            .to_string()
    } else {
        "Printer not found - is it switched on and in range?".to_string()
    })
}

/// Finds, connects to and prepares the printer; returns it with its write characteristic.
async fn connect(
    address: &str,
    say: &(dyn Fn(&str) + Send + Sync),
) -> Result<(Peripheral, btleplug::api::Characteristic), String> {
    say("Looking for Bluetooth adapter...");
    let manager = Manager::new()
        .await
        .map_err(|e| format!("Bluetooth unavailable: {e}"))?;
    let adapter = manager
        .adapters()
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .next()
        .ok_or("No Bluetooth adapter found")?;

    say("Searching for the printer...");
    adapter
        .start_scan(ScanFilter::default())
        .await
        .map_err(|e| format!("Bluetooth scan failed: {e}"))?;
    let printer = find_printer(&adapter, address).await;
    let _ = adapter.stop_scan().await;
    let printer = printer?;

    say("Connecting...");
    printer
        .connect()
        .await
        .map_err(|e| format!("Could not connect: {e}"))?;
    printer
        .discover_services()
        .await
        .map_err(|e| format!("Service discovery failed: {e}"))?;
    let write_char = printer
        .characteristics()
        .into_iter()
        .find(|c| c.uuid.to_string() == CHAR_WRITE)
        .ok_or("Printer write characteristic not found (is this an X6?)")?;
    Ok((printer, write_char))
}

/// Feeds paper without printing anything.
async fn run_feed(
    s: PrintSettings,
    tx: &Sender<PrintMsg>,
    wake: &(dyn Fn() + Send + Sync),
) -> Result<String, String> {
    let say = |m: &str| {
        let _ = tx.send(PrintMsg::Status(m.to_string()));
        wake();
    };
    let (printer, write_char) = connect(&s.address, &say).await?;
    say(&format!("Feeding {} dots...", s.feed));
    send(&printer, &write_char, &packet(0xA1, &s.feed.to_le_bytes())).await?;
    // Let the paper finish moving before dropping the connection.
    tokio::time::sleep(Duration::from_secs_f32(1.0 + s.feed as f32 / 150.0)).await;
    let _ = printer.disconnect().await;
    Ok(format!(
        "Fed {} dots (about {:.0} mm)",
        s.feed,
        s.feed as f32 / 8.0
    ))
}

async fn run(
    img: Bitmap,
    s: PrintSettings,
    tx: &Sender<PrintMsg>,
    wake: &(dyn Fn() + Send + Sync),
) -> Result<String, String> {
    let say = |m: &str| {
        let _ = tx.send(PrintMsg::Status(m.to_string()));
        wake();
    };
    let progress = |f: f32| {
        let _ = tx.send(PrintMsg::Progress(f.clamp(0.0, 1.0)));
        wake();
    };

    let (printer, write_char) = connect(&s.address, &say).await?;

    let rows = bitmap_rows(&img);
    let total_rows = rows.len().max(1) * s.copies as usize;
    let mut sent_rows = 0usize;

    for copy in 1..=s.copies {
        say(&if s.copies > 1 {
            format!("Printing copy {copy} of {}...", s.copies)
        } else {
            "Printing...".to_string()
        });
        let mut head = packet(0xA4, &[0x33]); // 200 dpi quality
        head.extend(packet(0xAF, &((s.energy as u16) * 4000).to_le_bytes())); // darkness
        head.extend(packet(0xBD, &[0x20])); // speed
        head.extend(packet(0xBE, &[0x00])); // image drawing mode
        head.extend(packet(
            0xA6,
            &[
                0xaa, 0x55, 0x17, 0x38, 0x44, 0x5f, 0x5f, 0x5f, 0x44, 0x38, 0x2c,
            ],
        ));
        send(&printer, &write_char, &head).await?;

        for row in &rows {
            send(&printer, &write_char, &packet(0xA2, row)).await?;
            tokio::time::sleep(Duration::from_millis(10)).await;
            sent_rows += 1;
            if sent_rows % 8 == 0 {
                progress(sent_rows as f32 / total_rows as f32);
            }
        }

        let mut tail = packet(0xA1, &s.feed.to_le_bytes()); // feed paper
        tail.extend(packet(0xA6, &[0xaa, 0x55, 0x17, 0, 0, 0, 0, 0, 0, 0, 0x17]));
        send(&printer, &write_char, &tail).await?;

        say("Finishing...");
        let wait = 2.0 + img.height() as f32 / 120.0;
        tokio::time::sleep(Duration::from_secs_f32(wait)).await;
    }
    progress(1.0);
    let _ = printer.disconnect().await;
    Ok(if s.copies > 1 {
        format!("Printed {} copies ({} rows each)", s.copies, img.height())
    } else {
        format!("Printed ({} rows)", img.height())
    })
}

/// Blocking paper feed (no printing); run it on a worker thread. Reports through `tx`.
pub fn feed(
    settings: PrintSettings,
    tx: Sender<PrintMsg>,
    wake: impl Fn() + Send + Sync + 'static,
) {
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            let _ = tx.send(PrintMsg::Failed(format!("Could not start runtime: {e}")));
            wake();
            return;
        }
    };
    let result = rt.block_on(run_feed(settings, &tx, &wake));
    let _ = tx.send(match result {
        Ok(m) => PrintMsg::Done(m),
        Err(e) => PrintMsg::Failed(e),
    });
    wake();
}

/// Blocking print job; run it on a worker thread. Reports through `tx`.
pub fn print(
    img: Bitmap,
    settings: PrintSettings,
    tx: Sender<PrintMsg>,
    wake: impl Fn() + Send + Sync + 'static,
) {
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            let _ = tx.send(PrintMsg::Failed(format!("Could not start runtime: {e}")));
            wake();
            return;
        }
    };
    let result = rt.block_on(run(img, settings, &tx, &wake));
    let _ = tx.send(match result {
        Ok(m) => PrintMsg::Done(m),
        Err(e) => PrintMsg::Failed(e),
    });
    wake();
}
