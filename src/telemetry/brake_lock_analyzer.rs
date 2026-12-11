use crate::telemetry::is_telemetry_point_analyzable;

use super::{
    FRONT_WHEELS, LOCK_SLIP_RATIO, REAR_WHEELS, TelemetryAnalyzer, TelemetryAnnotation,
    TelemetryData,
};

/// Minimum brake percentage to consider for brake lock detection
const MIN_BRAKE_PCT: f32 = 0.3;

pub(crate) struct BrakeLockAnalyzer {
    abs_activation_count: usize,
    in_braking_zone: bool,
    prev_brake: f32,
}

impl BrakeLockAnalyzer {
    pub(crate) fn new() -> Self {
        Self {
            abs_activation_count: 0,
            in_braking_zone: false,
            prev_brake: 0.0,
        }
    }
}

impl TelemetryAnalyzer for BrakeLockAnalyzer {
    fn analyze(
        &mut self,
        telemetry: &TelemetryData,
        _session_info: &super::SessionInfo,
    ) -> Vec<super::TelemetryAnnotation> {
        let mut output = Vec::new();

        // Skip analysis if doesn't meet requirements
        if !is_telemetry_point_analyzable(telemetry) {
            return output;
        }

        // Extract data from TelemetryData
        let brake = telemetry.brake.unwrap_or(0.0);
        let is_abs_active = telemetry.is_abs_active.unwrap_or(false);

        // Detect braking zone entry and exit
        if brake > MIN_BRAKE_PCT && self.prev_brake <= MIN_BRAKE_PCT {
            // Entering braking zone
            self.in_braking_zone = true;
            self.abs_activation_count = 0;
        } else if brake <= MIN_BRAKE_PCT && self.prev_brake > MIN_BRAKE_PCT {
            // Exiting braking zone
            self.in_braking_zone = false;
            self.abs_activation_count = 0;
        }

        if self.in_braking_zone && is_abs_active {
            self.abs_activation_count += 1;
        }

        // Preferred: per-wheel slip ratios (LMU). These catch lock-ups on cars without ABS
        // (Hypercars, LMP2) and tell front from rear. ABS holding the tires at peak slip is
        // not a lock-up, so this ignores ABS activations.
        let front_slip = telemetry.axle(FRONT_WHEELS, |w| w.slip_ratio);
        let rear_slip = telemetry.axle(REAR_WHEELS, |w| w.slip_ratio);
        if let (Some(front), Some(rear)) = (front_slip, rear_slip) {
            let is_locked = |slip: [f32; 2]| slip.iter().any(|s| *s < LOCK_SLIP_RATIO);
            if self.in_braking_zone && is_locked(front) {
                output.push(TelemetryAnnotation::FrontBrakeLock {
                    abs_activation_count: self.abs_activation_count,
                    is_front_lock: true,
                });
            }
            if self.in_braking_zone && is_locked(rear) {
                output.push(TelemetryAnnotation::RearBrakeLock {
                    abs_activation_count: self.abs_activation_count,
                    is_rear_lock: true,
                });
            }
            self.prev_brake = brake;
            return output;
        }

        // Fallback: ABS activity only. Without slip data we can't tell which axle is locking,
        // so the annotation is recorded but not classified as a front or rear lock.
        if self.in_braking_zone && is_abs_active {
            output.push(TelemetryAnnotation::FrontBrakeLock {
                abs_activation_count: self.abs_activation_count,
                is_front_lock: false,
            });
        }

        self.prev_brake = brake;
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::{SessionInfo, TelemetryData};
    use proptest::prelude::*;

    #[test]
    fn test_abs_activation_detected() {
        let mut analyzer = BrakeLockAnalyzer::new();
        let session_info = SessionInfo::default();

        // Enter braking zone
        let telemetry = TelemetryData {
            brake: Some(0.5),
            is_abs_active: Some(false),
            speed_mps: Some(10.),
            ..TelemetryData::default()
        };
        analyzer.analyze(&telemetry, &session_info);

        // ABS activates
        let telemetry = TelemetryData {
            brake: Some(0.8),
            is_abs_active: Some(true),
            speed_mps: Some(10.),
            ..TelemetryData::default()
        };

        let output = analyzer.analyze(&telemetry, &session_info);
        assert_eq!(output.len(), 1);
        match &output[0] {
            TelemetryAnnotation::FrontBrakeLock {
                abs_activation_count,
                is_front_lock: _,
            } => {
                assert_eq!(*abs_activation_count, 1);
            }
            _ => panic!("Expected FrontBrakeLock annotation"),
        }
    }

    #[test]
    fn test_no_detection_without_braking() {
        let mut analyzer = BrakeLockAnalyzer::new();
        let session_info = SessionInfo::default();

        // ABS active but no braking
        let telemetry = TelemetryData {
            brake: Some(0.1), // Below threshold
            is_abs_active: Some(true),
            ..TelemetryData::default()
        };

        let output = analyzer.analyze(&telemetry, &session_info);
        assert!(output.is_empty());
    }

    #[test]
    fn test_no_detection_without_abs() {
        let mut analyzer = BrakeLockAnalyzer::new();
        let session_info = SessionInfo::default();

        // Braking but no ABS
        let telemetry = TelemetryData {
            brake: Some(0.8),
            is_abs_active: Some(false),
            ..TelemetryData::default()
        };

        let output = analyzer.analyze(&telemetry, &session_info);
        assert!(output.is_empty());
    }

    #[test]
    fn test_abs_activation_count_increments() {
        let mut analyzer = BrakeLockAnalyzer::new();
        let session_info = SessionInfo::default();

        // Enter braking zone
        let telemetry = TelemetryData {
            brake: Some(0.5),
            is_abs_active: Some(false),
            speed_mps: Some(10.),
            ..TelemetryData::default()
        };
        analyzer.analyze(&telemetry, &session_info);

        // Multiple ABS activations
        for i in 1..=5 {
            let telemetry = TelemetryData {
                brake: Some(0.8),
                is_abs_active: Some(true),
                speed_mps: Some(10.),
                ..TelemetryData::default()
            };

            let output = analyzer.analyze(&telemetry, &session_info);
            assert_eq!(output.len(), 1);
            match &output[0] {
                TelemetryAnnotation::FrontBrakeLock {
                    abs_activation_count,
                    is_front_lock: _,
                } => {
                    assert_eq!(*abs_activation_count, i);
                }
                _ => panic!("Expected FrontBrakeLock annotation"),
            }
        }
    }

    #[test]
    fn test_braking_zone_reset() {
        let mut analyzer = BrakeLockAnalyzer::new();
        let session_info = SessionInfo::default();

        // First braking zone
        let telemetry = TelemetryData {
            brake: Some(0.5),
            is_abs_active: Some(false),
            speed_mps: Some(10.),
            ..TelemetryData::default()
        };
        analyzer.analyze(&telemetry, &session_info);

        // ABS activates
        let telemetry = TelemetryData {
            brake: Some(0.8),
            is_abs_active: Some(true),
            speed_mps: Some(10.),
            ..TelemetryData::default()
        };
        let output = analyzer.analyze(&telemetry, &session_info);
        assert_eq!(output.len(), 1);

        // Exit braking zone
        let telemetry = TelemetryData {
            brake: Some(0.1),
            is_abs_active: Some(false),
            speed_mps: Some(10.),
            ..TelemetryData::default()
        };
        analyzer.analyze(&telemetry, &session_info);

        // Enter new braking zone
        let telemetry = TelemetryData {
            brake: Some(0.5),
            is_abs_active: Some(false),
            speed_mps: Some(10.),
            ..TelemetryData::default()
        };
        analyzer.analyze(&telemetry, &session_info);

        // ABS activates in new zone - count should reset
        let telemetry = TelemetryData {
            brake: Some(0.8),
            is_abs_active: Some(true),
            speed_mps: Some(10.),
            ..TelemetryData::default()
        };
        let output = analyzer.analyze(&telemetry, &session_info);
        assert_eq!(output.len(), 1);
        match &output[0] {
            TelemetryAnnotation::FrontBrakeLock {
                abs_activation_count,
                is_front_lock: _,
            } => {
                assert_eq!(*abs_activation_count, 1); // Reset to 1
            }
            _ => panic!("Expected FrontBrakeLock annotation"),
        }
    }

    #[test]
    fn test_with_missing_brake_data() {
        let mut analyzer = BrakeLockAnalyzer::new();
        let session_info = SessionInfo::default();

        let telemetry = TelemetryData {
            brake: None,
            is_abs_active: Some(true),
            ..TelemetryData::default()
        };

        let output = analyzer.analyze(&telemetry, &session_info);
        assert!(output.is_empty());
    }

    #[test]
    fn test_with_missing_abs_data() {
        let mut analyzer = BrakeLockAnalyzer::new();
        let session_info = SessionInfo::default();

        let telemetry = TelemetryData {
            brake: Some(0.8),
            is_abs_active: None,
            ..TelemetryData::default()
        };

        let output = analyzer.analyze(&telemetry, &session_info);
        assert!(output.is_empty());
    }

    #[test]
    fn test_no_detection_with_pit_limiter_engaged() {
        let mut analyzer = BrakeLockAnalyzer::new();
        let session_info = SessionInfo::default();

        // Enter braking zone
        let telemetry = TelemetryData {
            brake: Some(0.5),
            is_abs_active: Some(false),
            is_pit_limiter_engaged: Some(false),
            ..TelemetryData::default()
        };
        analyzer.analyze(&telemetry, &session_info);

        // ABS activates but pit limiter is engaged
        let telemetry = TelemetryData {
            brake: Some(0.8),
            is_abs_active: Some(true),
            is_pit_limiter_engaged: Some(true), // Pit limiter engaged
            ..TelemetryData::default()
        };

        let output = analyzer.analyze(&telemetry, &session_info);
        // Should not detect anything when pit limiter is engaged
        assert!(output.is_empty());
    }

    // **Feature: setup-assistant, Property 16: Brake lock detection**
    // **Validates: Requirements 13.1**
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn prop_brake_lock_detection(
            brake_level in MIN_BRAKE_PCT + 0.01f32..1.0f32,
        ) {
            let mut analyzer = BrakeLockAnalyzer::new();
            let session_info = SessionInfo::default();

            // Enter braking zone
            let telemetry = TelemetryData {
                brake: Some(brake_level),
                is_abs_active: Some(false),
                speed_mps: Some(10.),
                ..TelemetryData::default()
            };
            analyzer.analyze(&telemetry, &session_info);

            // ABS activates during braking
            let telemetry = TelemetryData {
                brake: Some(brake_level),
                is_abs_active: Some(true),
                speed_mps: Some(10.),
                ..TelemetryData::default()
            };

            let output = analyzer.analyze(&telemetry, &session_info);

            // Property: For any telemetry with ABS active and brake application above threshold,
            // the analyzer should detect brake locking
            prop_assert_eq!(output.len(), 1);
            match &output[0] {
                TelemetryAnnotation::FrontBrakeLock {
                    abs_activation_count,
                    is_front_lock: _,
                } => {
                    prop_assert!(*abs_activation_count >= 1);
                }
                _ => prop_assert!(false, "Expected FrontBrakeLock annotation"),
            }
        }
    }
}

#[cfg(test)]
mod slip_ratio_tests {
    use super::*;
    use crate::telemetry::{SessionInfo, WheelDynamics, test_wheels};

    fn braking(front_slip: f32, rear_slip: f32, abs: bool) -> TelemetryData {
        let slip = |s| WheelDynamics {
            slip_ratio: Some(s),
            ..Default::default()
        };
        TelemetryData {
            brake: Some(0.9),
            speed_mps: Some(40.0),
            is_abs_active: Some(abs),
            wheels: test_wheels(slip(front_slip), slip(rear_slip)),
            ..Default::default()
        }
    }

    fn run(points: &[TelemetryData]) -> Vec<TelemetryAnnotation> {
        let mut analyzer = BrakeLockAnalyzer::new();
        let session = SessionInfo::default();
        points
            .iter()
            .flat_map(|p| analyzer.analyze(p, &session))
            .collect()
    }

    #[test]
    fn detects_front_lock_without_abs() {
        let output = run(&[braking(-0.05, -0.05, false), braking(-0.8, -0.05, false)]);
        assert_eq!(
            output,
            vec![TelemetryAnnotation::FrontBrakeLock {
                abs_activation_count: 0,
                is_front_lock: true
            }]
        );
    }

    #[test]
    fn detects_rear_lock() {
        let output = run(&[braking(-0.05, -0.05, false), braking(-0.05, -0.6, false)]);
        assert!(matches!(
            output.as_slice(),
            [TelemetryAnnotation::RearBrakeLock {
                is_rear_lock: true,
                ..
            }]
        ));
    }

    #[test]
    fn abs_holding_peak_slip_is_not_a_lock() {
        let output = run(&[braking(-0.1, -0.08, true), braking(-0.12, -0.1, true)]);
        assert!(output.is_empty());
    }
}
