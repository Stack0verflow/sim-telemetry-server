use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Debug)]
/**
 * Represents an error that can be returned by the API.
 *
 * * `status` - The HTTP status code associated with the error.
 * * `code` - A machine-readable error code (e.g. INVALID_CREDENTIALS).
 * * `message` - A human-readable error message.
 * * `field` - The specific field related to the error, if applicable.
 */
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
    field: Option<&'static str>,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: ErrorBody,
}

#[derive(Serialize)]
/**
 * Represents the body of an error response returned by the API.
 *
 * * `code` - A machine-readable error code (e.g. INVALID_CREDENTIALS).
 * * `message` - A human-readable error message.
 * * `field` - The specific field related to the error, if applicable.
 */
struct ErrorBody {
    code: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<&'static str>,
}

/**
 * Implementation of helper methods for creating common API errors.
 */
impl ApiError {
    /**
     * Creates a new API error representing a validation failure.
     *
     * # Arguments
     * * `message` - A human-readable error message describing the validation failure.
     * * `field` - The specific field related to the validation error.
     */
    pub fn validation(message: impl Into<String>, field: &'static str) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "VALIDATION_ERROR",
            message: message.into(),
            field: Some(field),
        }
    }

    /**
     * Creates a new API error representing an invalid JSON request.
     *
     * # Arguments
     * * `message` - A human-readable error message describing the invalid JSON.
     */
    pub fn invalid_json(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "INVALID_REQUEST",
            message: message.into(),
            field: None,
        }
    }

    /**
     * Creates a new API error indicating that the username is already taken.
     */
    pub fn username_taken() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            code: "USERNAME_TAKEN",
            message: "That username is already in use".to_string(),
            field: Some("username"),
        }
    }

    /**
     * Creates a new API error indicating that the email address is already taken.
     */
    pub fn email_taken() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            code: "EMAIL_TAKEN",
            message: "That email address is already in use".to_string(),
            field: Some("email"),
        }
    }

    /**
     * Creates a new API error indicating that the provided credentials are invalid.
     */
    pub fn invalid_credentials() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            code: "INVALID_CREDENTIALS",
            message: "Invalid username or password".to_string(),
            field: None,
        }
    }

    /**
     * Creates a new API error indicating that the current password is incorrect.
     */
    pub fn invalid_current_password() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            code: "INVALID_CURRENT_PASSWORD",
            message: "Current password is incorrect".to_string(),
            field: Some("currentPassword"),
        }
    }

    /**
     * Creates a new API error indicating that authentication is required.
     */
    pub fn unauthenticated() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            code: "UNAUTHENTICATED",
            message: "Authentication is required".to_string(),
            field: None,
        }
    }

    /**
     * Creates a new API error indicating that the requested user does not exist.
     */
    pub fn user_not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            code: "USER_NOT_FOUND",
            message: "User not found".to_string(),
            field: None,
        }
    }

    /**
     * Creates a new API error indicating that the requested setup does not exist.
     */
    pub fn setup_not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            code: "SETUP_NOT_FOUND",
            message: "Setup not found".to_string(),
            field: None,
        }
    }

    /**
     * Creates a new API error indicating that the requested session does not exist or is unavailable.
     */
    pub fn session_not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            code: "SESSION_NOT_FOUND",
            message: "Session not found".to_string(),
            field: None,
        }
    }

    /**
     * Creates a new API error indicating that the requested favorite setup does not exist.
     */
    pub fn setup_favorite_not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            code: "SETUP_FAVORITE_NOT_FOUND",
            message: "Favorite setup not found".to_string(),
            field: None,
        }
    }

    /**
     * Creates a new API error indicating that the request origin is not allowed.
     */
    pub fn origin_not_allowed() -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            code: "ORIGIN_NOT_ALLOWED",
            message: "Request origin is not allowed".to_string(),
            field: None,
        }
    }

    /**
     * Creates a new API error representing an internal server error.
     */
    pub fn internal() -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "INTERNAL_ERROR",
            message: "An internal server error occurred".to_string(),
            field: None,
        }
    }
}

impl IntoResponse for ApiError {
    /**
     * Converts the `ApiError` into an HTTP response.
     */
    fn into_response(self) -> Response {
        let body = ErrorResponse {
            error: ErrorBody {
                code: self.code,
                message: self.message,
                field: self.field,
            },
        };

        (self.status, Json(body)).into_response()
    }
}
