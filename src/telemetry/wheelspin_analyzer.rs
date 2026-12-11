use std::collections::HashMap;

use itertools::Itertools;
use simple_moving_average::{SMA, SumTreeSMA};

use crate::telemetry::is_telemetry_point_analyzable;

use super::{
    REAR_WHEELS, SPIN_SLIP_RATIO, SessionInfo, TelemetryAnalyzer, TelemetryAnnotation,
    TelemetryData,
};

/// Minimum throttle for measured slip or TC intervention to count as wheelspin
const MIN_WHEELSPIN_THROTTLE: f32 = 0.2;

pub struct WheelspinAnalyzer<const WINDOW_SIZE: usize> {
    cur_averages: HashMap<u32, f32>,
    telemetry_window: HashMap<u32, SumTreeSMA<f32, f32, WINDOW_SIZE>>,
    prev_gear: u32,
    prev_rpm: f32,
    cur_gear_points: HashMap<u32, usize>,
}

impl<const WINDOW_SIZE: usize> WheelspinAnalyzer<WINDOW_SIZE> {
    pub fn new() -> Self {
        Self {
            cur_averages: HashMap::new(),
            telemetry_window: HashMap::new(),
            prev_gear: 0,
            prev_rpm: 0.,
            cur_gear_points: HashMap::new(),
        }
    }
}

impl<const WINDOW_SIZE: usize> TelemetryAnalyzer for WheelspinAnalyzer<WINDOW_SIZE> {
    fn analyze(&mut self, telemetry: &TelemetryData, _: &SessionInfo) -> Vec<TelemetryAnnotation> {
        // process expected RPM growth by gear
        let mut output = Vec::new();

        // Skip analysis if doesn't meet requirements
        if !is_telemetry_point_analyzable(telemetry) {
            return output;
        }

        // Extract data from TelemetryData
        let cur_gear = telemetry.gear.unwrap_or(0).max(0) as u32;
        let cur_rpm = telemetry.engine_rpm.unwrap_or(0.0);
        let throttle = telemetry.throttle.unwrap_or(0.0);
        let brake = telemetry.brake.unwrap_or(0.0);

        // Preferred: the game measures it. Rear slip ratio (LMU) or traction control
        // intervening (LMU, ACC) both mean the driven wheels are spinning.
        let max_rear_slip = telemetry
            .axle(REAR_WHEELS, |w| w.slip_ratio)
            .map(|[left, right]| left.max(right));
        let is_measured_spin = throttle > MIN_WHEELSPIN_THROTTLE
            && (max_rear_slip.is_some_and(|slip| slip > SPIN_SLIP_RATIO)
                || telemetry.is_tc_active == Some(true));
        if is_measured_spin {
            output.push(TelemetryAnnotation::Wheelspin {
                avg_rpm_increase_per_gear: self.cur_averages.clone(),
                cur_gear,
                cur_rpm_increase: (cur_rpm - self.prev_rpm).max(0.0),
                rear_slip_ratio: max_rear_slip,
                is_wheelspin: true,
            });
        }
        // Direct slip measurement replaces the RPM heuristic entirely
        if max_rear_slip.is_some() {
            self.prev_rpm = cur_rpm;
            return output;
        }

        if cur_gear != self.prev_gear {
            self.prev_gear = cur_gear;
        } else {
            if cur_rpm > self.prev_rpm && cur_gear > 0 {
                let rpm_growth = cur_rpm - self.prev_rpm;

                if !is_measured_spin
                    && let Some(cur_average) = self.cur_averages.get(&cur_gear)
                    && rpm_growth > *cur_average
                    && *self.cur_gear_points.entry(cur_gear).or_insert(0) >= WINDOW_SIZE
                {
                    output.push(TelemetryAnnotation::Wheelspin {
                        avg_rpm_increase_per_gear: self.cur_averages.clone(),
                        cur_gear,
                        cur_rpm_increase: rpm_growth,
                        rear_slip_ratio: None,
                        is_wheelspin: true,
                    });
                }

                // we only add a data point to our average if the user is in full acceleration
                if throttle > 0.95 && brake == 0. {
                    self.telemetry_window
                        .entry(cur_gear)
                        .or_insert_with(SumTreeSMA::new)
                        .add_sample(rpm_growth);

                    if *self.cur_gear_points.entry(cur_gear).or_insert(0) < WINDOW_SIZE {
                        self.cur_gear_points.entry(cur_gear).and_modify(|e| *e += 1);
                    } else {
                        *self.cur_averages.entry(cur_gear).or_insert(0.) = *self
                            .telemetry_window
                            .get(&cur_gear)
                            .unwrap()
                            .get_sample_window_iter()
                            .sorted_by(|a, b| a.partial_cmp(b).unwrap())
                            .nth((WINDOW_SIZE as f32 * 0.9) as usize)
                            .unwrap();
                    }
                }
            }
            self.prev_rpm = cur_rpm;
        }

        output
    }
}

#[cfg(test)]
mod direct_signal_tests {
    use super::*;
    use crate::telemetry::{WheelDynamics, test_wheels};

    fn accelerating(rear_slip: f32, tc_active: bool) -> TelemetryData {
        let slip = |s| WheelDynamics {
            slip_ratio: Some(s),
            ..Default::default()
        };
        TelemetryData {
            gear: Some(3),
            engine_rpm: Some(6000.0),
            throttle: Some(1.0),
            brake: Some(0.0),
            speed_mps: Some(30.0),
            is_tc_active: Some(tc_active),
            wheels: test_wheels(slip(0.0), slip(rear_slip)),
            ..Default::default()
        }
    }

    #[test]
    fn detects_measured_rear_wheelspin() {
        let mut analyzer = WheelspinAnalyzer::<10>::new();
        let output = analyzer.analyze(&accelerating(0.4, false), &SessionInfo::default());
        assert!(matches!(
            output.as_slice(),
            [TelemetryAnnotation::Wheelspin { is_wheelspin: true, rear_slip_ratio: Some(s), .. }] if *s > 0.39
        ));
    }

    #[test]
    fn traction_control_intervening_counts_as_wheelspin() {
        let mut analyzer = WheelspinAnalyzer::<10>::new();
        let output = analyzer.analyze(&accelerating(0.1, true), &SessionInfo::default());
        assert_eq!(output.len(), 1);
    }

    #[test]
    fn normal_traction_is_not_wheelspin() {
        let mut analyzer = WheelspinAnalyzer::<10>::new();
        let output = analyzer.analyze(&accelerating(0.08, false), &SessionInfo::default());
        assert!(output.is_empty());
    }
}
