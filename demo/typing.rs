// Append only to a disposable copy of src/main.rs for the demo recording.
// Play the two title cards through the actual player without opening an input device.
#[test]
fn demo_typing() -> Result<()> {
    let paths = places()?;
    let (samples, problems) = sound::load(&paths.sounds)?;
    ensure!(problems.is_empty(), "could not read all samples");
    let mut player = Service::new(paths, samples, Arc::new(AtomicUsize::new(0)));
    ensure!(player.trouble.is_empty(), "invalid player configuration");
    ensure!(player.settings.buffer == 256, "use the 256 frame buffer");
    ensure!((player.settings.volume - 0.18).abs() < f32::EPSILON, "set volume to 18%");
    player.picker = Picker::new(18515);
    let title = [2_u64, 7, 10, 14, 17, 22, 26, 32, 39, 43, 47, 53];
    let end = [4_u64, 8, 11, 14, 17, 21, 29, 34, 37, 41, 46, 50, 54, 62];
    let lines = [("Ceramic Keys", title.as_slice()), ("hello omarchy\n", end.as_slice())];
    for (line, times) in lines {
        let start = Instant::now();
        for (key, frame) in line.chars().zip(times) {
            let group = match key {
                ' ' => Pool::Space,
                '\n' => Pool::Big,
                _ => Pool::Letters,
            };
            let micros = frame.saturating_mul(1_000_000).checked_div(30).context("frame rate")?;
            thread::sleep(Duration::from_micros(micros).saturating_sub(start.elapsed()));
            player.clack(group);
        }
        thread::sleep(Duration::from_secs(3).saturating_sub(start.elapsed()));
    }
    ensure!(player.played == 26, "a key did not play");
    Ok(())
}
