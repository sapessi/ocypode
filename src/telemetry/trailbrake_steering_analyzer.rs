use crate::telemetry::is_telemetry_point_analyzable;

use super::{SessionInfo, TelemetryAnalyzer, TelemetryData};

pub(crate) const MIN_TRAILBRAKING_PCT: f32 = 0.2;
pub(crate) const MAX_TRAILBRAKING_STEERING_ANGLE: f32 = 0.1;

pub struct TrailbrakeSteeringAnalyzer {
    max_trailbraking_steering_angle: f32,
    min_trailbraking_pct: f32,
}

impl TrailbrakeSteeringAnalyzer {
    pub fn new(max_trailbraking_steering_angle: f32, min_trailbraking_pct: f32) -> Self {
        Self {
            max_trailbraking_steering_angle,
            min_trailbraking_pct,
        }
    }
}

impl TelemetryAnalyzer for TrailbrakeSteeringAnalyzer {
    fn analyze(
        &mut self,
        telemetry: &TelemetryData,
        session_info: &SessionInfo,
    ) -> Vec<super::TelemetryAnnotation> {
        let mut output = Vec::new();

        // Skip analysis if doesn't meet requirements
        if !is_telemetry_point_analyzable(telemetry) {
            return output;
        }

        // Extract brake and steering data from TelemetryData
        let brake = telemetry.brake.unwrap_or(0.0);
        let steering_angle_rad = telemetry.steering_angle_rad.unwrap_or(0.0);
        let steering_pct = telemetry.steering_pct.unwrap_or(0.0);

        // nothing to process here if we cannot establish the current steering pct
        if session_info.max_steering_angle == 0. {
            return output;
        }
        // this should not be possible
        if steering_angle_rad > session_info.max_steering_angle {
            return output;
        }

        // we are braking... measure steering angle
        // steering is signed (-1.0 left to 1.0 right): check both directions
        if brake > self.min_trailbraking_pct
            && steering_pct.abs() > self.max_trailbraking_steering_angle
        {
            output.push(super::TelemetryAnnotation::TrailbrakeSteering {
                cur_trailbrake_steering: steering_pct,
                is_excessive_trailbrake_steering: true,
            });
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use crate::telemetry::TelemetryData;

    use super::*;

    fn default_analyzer() -> TrailbrakeSteeringAnalyzer {
        TrailbrakeSteeringAnalyzer::new(0.1, 0.2)
    }

    #[test]
    fn test_fails_if_no_max_steering() {
        let mut analyzer = default_analyzer();
        let telemetry_data = create_default_telemetry();
        let annotations = analyzer.analyze(&telemetry_data, &SessionInfo::default());
        assert!(annotations.is_empty());
    }

    #[test]
    fn test_doesnt_fire_with_low_brake() {
        let mut analyzer = default_analyzer();
        let telemetry_data = TelemetryData {
            brake: Some(0.1),
            ..create_default_telemetry()
        };
        let session_info = SessionInfo {
            max_steering_angle: 0.5,
            ..Default::default()
        };
        assert!(analyzer.analyze(&telemetry_data, &session_info).is_empty());
    }

    #[test]
    fn test_fires_for_both_steering_directions() {
        let session_info = SessionInfo {
            max_steering_angle: 0.5,
            ..Default::default()
        };
        for steering_pct in [0.3, -0.3] {
            let mut analyzer = default_analyzer();
            let telemetry_data = TelemetryData {
                brake: Some(0.5),
                speed_mps: Some(30.0),
                steering_pct: Some(steering_pct),
                steering_angle_rad: Some(steering_pct * 0.5),
                ..create_default_telemetry()
            };
            let annotations = analyzer.analyze(&telemetry_data, &session_info);
            assert_eq!(annotations.len(), 1, "steering {steering_pct} should fire");
        }
    }

    #[test]
    fn test_doesnt_fire_when_straight() {
        let mut analyzer = default_analyzer();
        let telemetry_data = TelemetryData {
            brake: Some(0.9),
            speed_mps: Some(30.0),
            steering_pct: Some(-0.02),
            steering_angle_rad: Some(-0.01),
            ..create_default_telemetry()
        };
        let session_info = SessionInfo {
            max_steering_angle: 0.5,
            ..Default::default()
        };
        assert!(analyzer.analyze(&telemetry_data, &session_info).is_empty());
    }

    fn create_default_telemetry() -> TelemetryData {
        TelemetryData {
            gear: Some(1),
            speed_mps: Some(0.0),
            engine_rpm: Some(0.0),
            max_engine_rpm: Some(6000.0),
            shift_point_rpm: Some(5500.0),
            throttle: Some(0.0),
            brake: Some(0.0),
            clutch: Some(0.0),
            ..Default::default()
        }
    }
}
