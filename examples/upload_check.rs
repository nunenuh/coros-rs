//! WRITES to your account, then cleans up. Needs COROS_ALLOW_WRITES=1.
//! Uploads a synthetic FIT run dated 2020 (generated here, no real data), finds the activity
//! it created by diffing the list, and deletes ONLY an activity that is new and started in 2020.
use coros::{ActivityQuery, Coros};

fn crc16(data: &[u8]) -> u16 {
    const T: [u16; 16] = [
        0x0000, 0xCC01, 0xD801, 0x1400, 0xF001, 0x3C00, 0x2800, 0xE401, 0xA001, 0x6C00, 0x7800,
        0xB401, 0x5000, 0x9C01, 0x8801, 0x4400,
    ];
    let mut crc = 0u16;
    for &b in data {
        let mut tmp = T[(crc & 0xF) as usize];
        crc = (crc >> 4) & 0x0FFF;
        crc = crc ^ tmp ^ T[(b & 0xF) as usize];
        tmp = T[(crc & 0xF) as usize];
        crc = (crc >> 4) & 0x0FFF;
        crc = crc ^ tmp ^ T[((b >> 4) & 0xF) as usize];
    }
    crc
}

fn def(local: u8, global: u16, fields: &[(u8, u8, u8)]) -> Vec<u8> {
    let mut v = vec![0x40 | local, 0, 0];
    v.extend_from_slice(&global.to_le_bytes());
    v.push(fields.len() as u8);
    for (n, size, ty) in fields {
        v.extend_from_slice(&[*n, *size, *ty]);
    }
    v
}

/// A 20 minute, 4 km run starting 2020-06-01 08:00:00 UTC, near latitude 0, longitude 0.
fn synthetic_fit() -> Vec<u8> {
    let start: u32 = 1590998400 - 631065600; // 2020-06-01 08:00:00 UTC, FIT epoch seconds
    let mut d = Vec::new();
    // file_id
    d.extend(def(
        0,
        0,
        &[
            (0, 1, 0x00),
            (1, 2, 0x84),
            (2, 2, 0x84),
            (4, 4, 0x86),
            (3, 4, 0x8C),
        ],
    ));
    d.push(0);
    d.push(4);
    d.extend(255u16.to_le_bytes());
    d.extend(0u16.to_le_bytes());
    d.extend(start.to_le_bytes());
    d.extend(12345u32.to_le_bytes());
    let nonce = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        % 60000) as u16;
    // device_info: timestamp, device_index, manufacturer, product
    d.extend(def(
        5,
        23,
        &[(253, 4, 0x86), (0, 1, 0x02), (2, 2, 0x84), (4, 2, 0x84)],
    ));
    d.push(5);
    d.extend(start.to_le_bytes());
    d.push(0);
    d.extend(255u16.to_le_bytes());
    d.extend(nonce.to_le_bytes());
    // event start: timestamp, event(0 timer), event_type(0 start)
    d.extend(def(6, 21, &[(253, 4, 0x86), (0, 1, 0x00), (1, 1, 0x00)]));
    d.push(6);
    d.extend(start.to_le_bytes());
    d.push(0);
    d.push(0);
    // record: timestamp, lat, long, distance (cm), speed (mm/s), heart_rate
    d.extend(def(
        1,
        20,
        &[
            (253, 4, 0x86),
            (0, 4, 0x85),
            (1, 4, 0x85),
            (5, 4, 0x86),
            (6, 2, 0x84),
            (3, 1, 0x02),
        ],
    ));
    for i in 0..=120u32 {
        d.push(1);
        d.extend((start + i * 10).to_le_bytes());
        d.extend((1000 + (i as i32) * 20).to_le_bytes());
        d.extend((1000 + (i as i32) * 15).to_le_bytes());
        d.extend((i * 3333).to_le_bytes());
        d.extend(3333u16.to_le_bytes());
        d.push(140 + (i % 10) as u8);
    }
    let end = start + 1200;
    // event stop_all
    d.push(6);
    d.extend((start + 1200).to_le_bytes());
    d.push(0);
    d.push(4);
    // lap
    d.extend(def(
        2,
        19,
        &[
            (253, 4, 0x86),
            (2, 4, 0x86),
            (7, 4, 0x86),
            (8, 4, 0x86),
            (9, 4, 0x86),
        ],
    ));
    d.push(2);
    d.extend(end.to_le_bytes());
    d.extend(start.to_le_bytes());
    d.extend(1_200_000u32.to_le_bytes());
    d.extend(1_200_000u32.to_le_bytes());
    d.extend(400_000u32.to_le_bytes());
    // session
    d.extend(def(
        3,
        18,
        &[
            (253, 4, 0x86),
            (2, 4, 0x86),
            (7, 4, 0x86),
            (8, 4, 0x86),
            (9, 4, 0x86),
            (5, 1, 0x00),
            (6, 1, 0x00),
            (25, 2, 0x84),
            (26, 2, 0x84),
        ],
    ));
    d.push(3);
    d.extend(end.to_le_bytes());
    d.extend(start.to_le_bytes());
    d.extend(1_200_000u32.to_le_bytes());
    d.extend(1_200_000u32.to_le_bytes());
    d.extend(400_000u32.to_le_bytes());
    d.push(1);
    d.push(0);
    d.extend(0u16.to_le_bytes());
    d.extend(1u16.to_le_bytes());
    // activity
    d.extend(def(
        4,
        34,
        &[
            (253, 4, 0x86),
            (0, 4, 0x86),
            (1, 2, 0x84),
            (2, 1, 0x00),
            (3, 1, 0x00),
            (4, 1, 0x00),
        ],
    ));
    d.push(4);
    d.extend(end.to_le_bytes());
    d.extend(1_200_000u32.to_le_bytes());
    d.extend(1u16.to_le_bytes());
    d.push(0);
    d.push(26);
    d.push(1);
    let mut h = vec![14, 0x20];
    h.extend(2132u16.to_le_bytes());
    h.extend((d.len() as u32).to_le_bytes());
    h.extend(b".FIT");
    let hc = crc16(&h);
    h.extend(hc.to_le_bytes());
    let mut out = h;
    out.extend(d);
    let c = crc16(&out);
    out.extend(c.to_le_bytes());
    out
}

async fn ids(c: &Coros) -> Vec<(String, Option<i64>, coros::SportType)> {
    c.activities(&ActivityQuery::default())
        .await
        .unwrap()
        .into_iter()
        .map(|a| (a.label_id, a.date, a.sport))
        .collect()
}

#[tokio::main]
async fn main() {
    if std::env::var("COROS_ALLOW_WRITES").as_deref() != Ok("1") {
        eprintln!("refusing: set COROS_ALLOW_WRITES=1");
        std::process::exit(2);
    }
    let (Ok(e), Ok(p)) = (
        std::env::var("COROS_EMAIL"),
        std::env::var("COROS_PASSWORD"),
    ) else {
        std::process::exit(2)
    };
    let c = Coros::builder().login(&e, &p).await.unwrap();
    let before = ids(&c).await;
    println!("activities before: {}", before.len());
    if std::env::var("DELETE_LEFTOVER").is_ok() {
        let old: Vec<_> = before
            .iter()
            .filter(|a| a.1.map(|d| d / 10000) == Some(2020))
            .collect();
        println!("2020 leftovers: {}", old.len());
        if old.len() == 1 {
            let r = c.delete_activity(&old[0].0, old[0].2).await;
            println!("delete leftover: {r:?}");
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            println!("activities now: {}", ids(&c).await.len());
        }
        return;
    }
    let fit = synthetic_fit();
    println!("synthetic fit: {} bytes", fit.len());
    if let Ok(path) = std::env::var("FIT_DUMP") {
        std::fs::write(path, &fit).unwrap();
    }
    if std::env::args().any(|a| a == "--dry") {
        return;
    }
    match c.upload_fit("coros-rs-check.fit", fit).await {
        Ok(v) => println!(
            "upload: ok, reply keys {:?}",
            v.as_object().map(|m| m.keys().collect::<Vec<_>>())
        ),
        Err(e) => {
            println!("upload: ERR {e}");
            return;
        }
    }
    let mut found = None;
    for i in 0..20 {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let now = ids(&c).await;
        let new: Vec<_> = now
            .iter()
            .filter(|a| !before.iter().any(|b| b.0 == a.0))
            .collect();
        if !new.is_empty() {
            println!("after ~{}s: {} new activity", (i + 1) * 3, new.len());
            found = Some(new.into_iter().cloned().collect::<Vec<_>>());
            break;
        }
    }
    let Some(new) = found else {
        println!("no new activity appeared; nothing to delete");
        return;
    };
    if new.len() != 1 {
        println!("STOP: expected exactly one new activity");
        return;
    }
    let (id, date, sport) = new[0].clone();
    println!("new activity date year: {:?}", date.map(|d| d / 10000));
    if date.map(|d| d / 10000) != Some(2020) {
        println!("STOP: new activity is not the 2020 synthetic one; not deleting");
        return;
    }
    // Edit only this synthetic activity, read it back, then it is deleted below.
    let edit = coros::ActivityEdit::new()
        .name("coros-rs edit check")
        .feel(3)
        .note("coros-rs edit check note");
    println!("edit: {:?}", c.update_activity(&id, &edit).await);
    if let Ok(d) = c.activity(&id, sport).await {
        println!(
            "read back: name={:?} feel={:?} note={:?}",
            d.summary.as_ref().and_then(|s| s.name.clone()),
            d.raw["sportFeelInfo"]["feelType"],
            d.raw["sportFeelInfo"]["sportNote"]
        );
    }
    for n in [100usize, 200, 201] {
        let r = c.rename_activity(&id, &"n".repeat(n)).await;
        println!("name of {n} chars: {r:?}");
    }
    match c.delete_activity(&id, sport).await {
        Ok(()) => println!("delete: ok"),
        Err(e) => println!("delete: ERR {e}"),
    }
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    let after = ids(&c).await;
    println!(
        "activities after: {}  same ids as before: {}",
        after.len(),
        after.iter().all(|a| before.iter().any(|b| b.0 == a.0)) && after.len() == before.len()
    );
}
