#![forbid(unsafe_code)]

use thiserror::Error;

use crate::workflow::StepStatus;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProtocolError {
    #[error("invalid step number: {0} (must be between 1 and 20)")]
    InvalidStepNumber(u8),

    #[error("step is locked and cannot be modified")]
    StepLocked,

    #[error("invalid transition from {from:?} with action {action}")]
    InvalidTransition { from: StepStatus, action: String },

    #[error("note is required for QC result")]
    NoteRequiredForQc,

    #[error("defect_code is required when QC result is DEFECT")]
    DefectCodeRequired,

    #[error("unauthorized action")]
    Unauthorized,

    #[error("invalid token: {0}")]
    InvalidToken(String),

    #[error("token expired")]
    TokenExpired,

    #[error("forbidden: {0}")]
    Forbidden(String),
}
