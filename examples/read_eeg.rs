//! Example: poll EEG band powers for ~10 seconds and print per-poll averages.
use neurosity::prelude::*;
use neurosity::dsp::BandPowers;
use std::time::Duration;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let device_id = std::env::var("NEUROSITY_DEVICE_ID").expect("Set NEUROSITY_DEVICE_ID");
    let email     = std::env::var("NEUROSITY_EMAIL").expect("Set NEUROSITY_EMAIL");
    let password  = std::env::var("NEUROSITY_PASSWORD").expect("Set NEUROSITY_PASSWORD");
    let mut client = NeurosityClient::new(&device_id);
    client.login(&Credentials { email, password })?;
    let info = client.get_info()?;
    println!("Connected: {} ({} Hz, {} ch)\n", info.device_nickname, info.sampling_rate, info.channels);
    println!("{:>4}  {:>7}  {:>7}  {:>7}  {:>7}  {:>7}", "#", "δ Delta", "θ Theta", "α Alpha", "β Beta", "γ Gamma");
    for i in 1..=20 {
        let pbp = client.brainwaves_power_by_band()?;
        let bp  = BandPowers::from_power_by_band(&pbp).normalised();
        println!(
            "{:>4}  {:>6.1}%  {:>6.1}%  {:>6.1}%  {:>6.1}%  {:>6.1}%",
            i,
            bp.delta * 100.0, bp.theta * 100.0,
            bp.alpha * 100.0, bp.beta  * 100.0, bp.gamma * 100.0,
        );
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}
