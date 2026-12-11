//! Conversion of Le Mans Ultimate telemetry into [`TelemetryData`].
//!
//! LMU is built on the rFactor 2 engine, so its data follows rFactor 2 conventions:
//! - local vehicle coordinates: +x points out the left side, +y up, +z out the back of the car
//! - the orientation matrix rows convert local vectors into world X, Y and Z
//! - tire temperatures are in Kelvin
//! - scoring sector index 0 is the *last* sector (sector 3)

#![cfg_attr(not(windows), allow(dead_code))]

use simetry::le_mans_ultimate::{Vec3, VehicleTelemetry, WheelTelemetry};

use super::{AdjustableSetting, CarSettings, TireInfo, WheelDynamics};

/// Below this ground speed (m/s) slip ratios are too noisy to be meaningful.
const MIN_SLIP_RATIO_SPEED_MPS: f64 = 3.0;

/// Absolute zero offset used to convert LMU's Kelvin temperatures to Celsius.
const KELVIN_TO_CELSIUS: f64 = 273.15;

/// Pitch, roll and yaw angles (radians) from an rFactor 2 style orientation matrix.
pub(crate) fn orientation_angles(ori: &[Vec3; 3]) -> (f32, f32, f32) {
    let [row_x, row_y, row_z] = ori;
    let pitch = (-row_y.z).atan2((row_x.z * row_x.z + row_z.z * row_z.z).sqrt());
    let roll = row_y
        .x
        .atan2((row_x.x * row_x.x + row_z.x * row_z.x).sqrt());
    let yaw = row_z.x.atan2(row_z.z);
    (pitch as f32, roll as f32, yaw as f32)
}

/// Converts a vector in local vehicle coordinates into world coordinates.
pub(crate) fn local_to_world(ori: &[Vec3; 3], local: &Vec3) -> (f32, f32, f32) {
    let dot = |row: &Vec3| row.x * local.x + row.y * local.y + row.z * local.z;
    (
        dot(&ori[0]) as f32,
        dot(&ori[1]) as f32,
        dot(&ori[2]) as f32,
    )
}

/// Steering wheel angle in radians from the normalized input (-1.0 to 1.0) and the physical
/// lock-to-lock wheel range in degrees. Returns `None` when the range is unknown.
pub(crate) fn steering_angle_rad(steering: f64, physical_range_deg: f32) -> Option<f32> {
    if physical_range_deg > 0.0 && physical_range_deg.is_finite() {
        Some((steering * (physical_range_deg as f64 / 2.0).to_radians()) as f32)
    } else {
        None
    }
}

/// Maximum steering angle (radians) to either side, from the lock-to-lock range in degrees.
// Only used by the live producer, which the library target does not include.
#[allow(unused)]
pub(crate) fn max_steering_angle_rad(physical_range_deg: f32) -> Option<f32> {
    steering_angle_rad(1.0, physical_range_deg)
}

/// Builds tire info in Celsius from LMU's Kelvin readings.
///
/// Surface temperatures come from the tread (`temperature`) and carcass temperatures from the
/// innermost rubber layer, both ordered left/center/right.
pub(crate) fn tire_info(surface_k: [f64; 3], inner_layer_k: [f64; 3]) -> TireInfo {
    let c = |k: f64| (k - KELVIN_TO_CELSIUS) as f32;
    TireInfo {
        left_carcass_temp: c(inner_layer_k[0]),
        middle_carcass_temp: c(inner_layer_k[1]),
        right_carcass_temp: c(inner_layer_k[2]),
        left_surface_temp: c(surface_k[0]),
        middle_surface_temp: c(surface_k[1]),
        right_surface_temp: c(surface_k[2]),
    }
}

/// Longitudinal slip ratio from wheel rotation and ground speed at the contact patch.
///
/// Uses magnitudes, since rFactor 2 reports forward rotation and velocity as negative values.
/// Returns `None` at low speed or when the tire radius is unknown.
pub(crate) fn slip_ratio(rotation_rps: f64, radius_cm: u8, ground_vel_mps: f64) -> Option<f32> {
    let ground = ground_vel_mps.abs();
    if radius_cm == 0 || ground < MIN_SLIP_RATIO_SPEED_MPS {
        return None;
    }
    let wheel_surface_speed = rotation_rps.abs() * f64::from(radius_cm) / 100.0;
    Some(((wheel_surface_speed - ground) / ground) as f32)
}

/// Per-wheel dynamics from LMU's wheel telemetry.
pub(crate) fn wheel_dynamics(wheel: &WheelTelemetry) -> WheelDynamics {
    WheelDynamics {
        slip_ratio: slip_ratio(
            wheel.rotation,
            wheel.static_undeflected_radius,
            wheel.longitudinal_ground_vel,
        ),
        grip_fract: Some(wheel.grip_fract.clamp(0.0, 1.0) as f32),
        ride_height_m: Some(wheel.ride_height as f32),
        optimal_temp_c: (wheel.optimal_temp > 0.0).then_some(wheel.optimal_temp),
    }
}

/// An LMU in-car setting; a maximum of 0 means the car doesn't have it.
fn setting(value: u8, max: u8) -> Option<AdjustableSetting> {
    Some(AdjustableSetting {
        value,
        max: Some(max),
    })
}

/// Driver aids and in-car adjustable settings from LMU's vehicle telemetry.
pub(crate) fn car_settings(t: &VehicleTelemetry) -> CarSettings {
    CarSettings {
        tc: setting(t.tc, t.tc_max),
        tc_slip: setting(t.tc_slip, t.tc_slip_max),
        tc_cut: setting(t.tc_cut, t.tc_cut_max),
        abs: setting(t.abs, t.abs_max),
        brake_migration: setting(t.migration, t.migration_max),
        front_anti_roll_bar: setting(t.front_anti_sway, t.front_anti_sway_max),
        rear_anti_roll_bar: setting(t.rear_anti_sway, t.rear_anti_sway_max),
        // LMU reports the fraction of braking on the rear axle
        front_brake_bias_pct: (t.rear_brake_bias > 0.0).then_some((1.0 - t.rear_brake_bias) as f32),
    }
}

/// Converts LMU's scoring sector index (0 = sector 3, 1 = sector 1, 2 = sector 2) into a
/// 1-based sector number.
pub(crate) fn track_sector(sector: i8) -> Option<u8> {
    match sector {
        0 => Some(3),
        1 => Some(1),
        2 => Some(2),
        _ => None,
    }
}

/// Fraction of the lap completed, clamped to 0.0..=1.0.
pub(crate) fn lap_fraction(lap_dist_m: f64, track_length_m: f64) -> Option<f32> {
    if track_length_m > 0.0 {
        Some((lap_dist_m / track_length_m).clamp(0.0, 1.0) as f32)
    } else {
        None
    }
}

/// LMU reports missing lap times as zero or negative values.
pub(crate) fn lap_time_s(time_s: f64) -> Option<f32> {
    if time_s > 0.0 {
        Some(time_s as f32)
    } else {
        None
    }
}

/// Track length formatted like the other games' session info, e.g. `"13.63 km"`.
// Only used by the live producer, which the library target does not include.
#[allow(unused)]
pub(crate) fn track_length_km(track_length_m: f64) -> String {
    if track_length_m > 0.0 {
        format!("{:.2} km", track_length_m / 1000.0)
    } else {
        String::new()
    }
}

#[cfg(windows)]
impl super::TelemetryData {
    /// Convert a Le Mans Ultimate SimState to TelemetryData.
    ///
    /// LMU exposes most of the rFactor 2 internals through its built-in shared memory, so this
    /// is the most complete conversion of all supported games:
    /// - Vehicle state, inputs (driver's unfiltered pedal and steering inputs) and flags
    /// - Lap distance/progress, sector, lap number and lap times
    /// - World position and velocity
    /// - Local accelerations, orientation and rotation rates
    /// - ABS activation and tire temperatures for all four wheels
    ///
    /// GPS coordinates are not available. When the player is not in a car (e.g. in the garage
    /// menus), only session level fields are populated.
    pub fn from_lmu_state(state: &simetry::le_mans_ultimate::SimState, point_no: usize) -> Self {
        use simetry::Moment;
        use std::time::{SystemTime, UNIX_EPOCH};
        use uom::si::angular_velocity::revolution_per_minute;
        use uom::si::velocity::meter_per_second;

        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();

        let telemetry = state.player_telemetry();
        let scoring = state.player_scoring();
        let track_length_m = state.scoring.scoring_info.lap_dist;

        let max_engine_rpm = state
            .vehicle_max_engine_rotation_speed()
            .map(|rpm| rpm.get::<revolution_per_minute>() as f32);
        let shift_point_rpm = state
            .shift_point()
            .map(|rpm| rpm.get::<revolution_per_minute>() as f32)
            .or_else(|| max_engine_rpm.map(|max_rpm| max_rpm * super::ESTIMATED_OPTIMAL_SHIFT_PCT));

        let pedals = state.pedals_raw();
        let lap_distance_m = scoring.map(|s| s.lap_dist as f32);
        let lap_distance_pct = scoring.and_then(|s| lap_fraction(s.lap_dist, track_length_m));

        let world_velocity = telemetry.map(|t| local_to_world(&t.ori, &t.local_vel));
        let orientation = telemetry.map(|t| orientation_angles(&t.ori));
        let wheel_info = |index: usize| {
            telemetry.map(|t| {
                let wheel = &t.wheels[index];
                tire_info(wheel.temperature, wheel.tire_inner_layer_temperature)
            })
        };

        Self {
            point_no,
            timestamp_ms,
            game_source: super::GameSource::LMU,
            gear: state.vehicle_gear(),
            speed_mps: state
                .vehicle_velocity()
                .map(|v| v.get::<meter_per_second>() as f32),
            engine_rpm: state
                .vehicle_engine_rotation_speed()
                .map(|rpm| rpm.get::<revolution_per_minute>() as f32),
            max_engine_rpm,
            shift_point_rpm,
            throttle: pedals.as_ref().map(|p| p.throttle as f32),
            brake: pedals.as_ref().map(|p| p.brake as f32),
            clutch: pedals.as_ref().map(|p| p.clutch as f32),
            steering_angle_rad: telemetry.and_then(|t| {
                steering_angle_rad(t.unfiltered_steering, t.physical_steering_wheel_range)
            }),
            steering_pct: telemetry.map(|t| t.unfiltered_steering as f32),
            lap_distance_m,
            lap_distance_pct,
            lap_number: telemetry.map(|t| t.lap_number.max(0) as u32),
            world_position_x: telemetry.map(|t| t.pos.x as f32),
            world_position_y: telemetry.map(|t| t.pos.y as f32),
            world_position_z: telemetry.map(|t| t.pos.z as f32),
            world_velocity_x: world_velocity.map(|v| v.0),
            world_velocity_y: world_velocity.map(|v| v.1),
            world_velocity_z: world_velocity.map(|v| v.2),
            track_position_pct: lap_distance_pct,
            track_sector: scoring.and_then(|s| track_sector(s.sector)),
            last_lap_time_s: scoring.and_then(|s| lap_time_s(s.last_lap_time)),
            best_lap_time_s: scoring.and_then(|s| lap_time_s(s.best_lap_time)),
            is_pit_limiter_engaged: state.is_pit_limiter_engaged(),
            is_in_pit_lane: state.is_vehicle_in_pit_lane(),
            is_abs_active: telemetry.map(|t| t.abs_active),
            latitude_deg: None,
            longitude_deg: None,
            lateral_accel_mps2: telemetry.map(|t| t.local_accel.x as f32),
            // local +z points out the back of the car, so forward acceleration is -z
            longitudinal_accel_mps2: telemetry.map(|t| -t.local_accel.z as f32),
            pitch_rad: orientation.map(|o| o.0),
            pitch_rate_rps: telemetry.map(|t| t.local_rot.x as f32),
            roll_rad: orientation.map(|o| o.1),
            roll_rate_rps: telemetry.map(|t| t.local_rot.z as f32),
            yaw_rad: orientation.map(|o| o.2),
            yaw_rate_rps: telemetry.map(|t| t.local_rot.y as f32),
            lf_tire_info: wheel_info(0),
            rf_tire_info: wheel_info(1),
            lr_tire_info: wheel_info(2),
            rr_tire_info: wheel_info(3),
            is_tc_active: telemetry.map(|t| t.tc_active),
            wheels: telemetry.map(|t| t.wheels.each_ref().map(wheel_dynamics)),
            car_settings: telemetry.map(car_settings),
            annotations: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3 { x, y, z }
    }

    fn identity() -> [Vec3; 3] {
        [v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(0.0, 0.0, 1.0)]
    }

    /// Orientation matrix for a car rotated by `yaw` radians around the vertical axis.
    fn yawed(yaw: f64) -> [Vec3; 3] {
        let (s, c) = yaw.sin_cos();
        [v(c, 0.0, s), v(0.0, 1.0, 0.0), v(-s, 0.0, c)]
    }

    fn assert_close(actual: f32, expected: f64) {
        assert!(
            (actual as f64 - expected).abs() < 1e-5,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn identity_orientation_has_no_rotation() {
        let (pitch, roll, yaw) = orientation_angles(&identity());
        assert_close(pitch, 0.0);
        assert_close(roll, 0.0);
        assert_close(yaw, 0.0);
    }

    #[test]
    fn yaw_is_extracted_from_orientation() {
        for yaw in [0.3, -1.2, FRAC_PI_2] {
            let (pitch, roll, actual) = orientation_angles(&yawed(yaw));
            assert_close(pitch, 0.0);
            assert_close(roll, 0.0);
            assert_close(actual, -yaw);
        }
    }

    #[test]
    fn local_velocity_is_rotated_into_world_space() {
        let local = v(0.0, 0.0, -50.0); // driving forward at 50 m/s
        let (x, y, z) = local_to_world(&identity(), &local);
        assert_close(x, 0.0);
        assert_close(y, 0.0);
        assert_close(z, -50.0);

        let (x, y, z) = local_to_world(&yawed(FRAC_PI_2), &local);
        assert_close(x, -50.0);
        assert_close(y, 0.0);
        assert_close(z, 0.0);
        assert_close(((x * x + y * y + z * z) as f64).sqrt() as f32, 50.0);
    }

    #[test]
    fn slip_ratio_detects_lock_and_spin() {
        // 0.33 m radius at 30 m/s rolls at ~90.9 rad/s
        assert!(slip_ratio(-90.9, 33, -30.0).unwrap().abs() < 0.01);
        assert_close(slip_ratio(0.0, 33, -30.0).unwrap(), -1.0);
        assert!(slip_ratio(-120.0, 33, -30.0).unwrap() > 0.3);
        assert!(
            slip_ratio(-10.0, 33, -1.0).is_none(),
            "ignored at low speed"
        );
        assert!(
            slip_ratio(-90.9, 0, -30.0).is_none(),
            "ignored without a radius"
        );
    }

    #[test]
    fn steering_angle_uses_half_of_physical_range() {
        assert_close(steering_angle_rad(1.0, 540.0).unwrap(), 270f64.to_radians());
        assert_close(
            steering_angle_rad(-0.5, 360.0).unwrap(),
            -90f64.to_radians(),
        );
        assert_close(max_steering_angle_rad(900.0).unwrap(), 450f64.to_radians());
        assert!(steering_angle_rad(0.5, 0.0).is_none());
        assert!(steering_angle_rad(0.5, f32::NAN).is_none());
    }

    #[test]
    fn tire_temperatures_are_converted_to_celsius() {
        let info = tire_info([363.15, 358.15, 353.15], [373.15, 368.15, 366.15]);
        assert_close(info.left_surface_temp, 90.0);
        assert_close(info.middle_surface_temp, 85.0);
        assert_close(info.right_surface_temp, 80.0);
        assert_close(info.left_carcass_temp, 100.0);
        assert_close(info.middle_carcass_temp, 95.0);
        assert_close(info.right_carcass_temp, 93.0);
    }

    #[test]
    fn sectors_are_remapped_to_one_based() {
        assert_eq!(track_sector(1), Some(1));
        assert_eq!(track_sector(2), Some(2));
        assert_eq!(track_sector(0), Some(3));
        assert_eq!(track_sector(-1), None);
        assert_eq!(track_sector(3), None);
    }

    #[test]
    fn lap_fraction_is_clamped() {
        assert_close(lap_fraction(6813.0, 13626.0).unwrap(), 0.5);
        assert_close(lap_fraction(-5.0, 13626.0).unwrap(), 0.0);
        assert_close(lap_fraction(14000.0, 13626.0).unwrap(), 1.0);
        assert!(lap_fraction(100.0, 0.0).is_none());
    }

    #[test]
    fn missing_lap_times_are_none() {
        assert_eq!(lap_time_s(0.0), None);
        assert_eq!(lap_time_s(-1.0), None);
        assert_close(lap_time_s(225.5).unwrap(), 225.5);
    }

    #[test]
    fn track_length_is_formatted_in_km() {
        assert_eq!(track_length_km(13626.0), "13.63 km");
        assert_eq!(track_length_km(0.0), "");
    }
}
