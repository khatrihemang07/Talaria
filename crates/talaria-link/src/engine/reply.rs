//! Answers, and the body that carries a change stream.

use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll};

use hyper::body::{Body, Bytes, Frame};
use hyper::header::{self, HeaderValue};
use hyper::{Response, StatusCode};
use serde::Serialize;
use talaria_core::{AppError, ErrorCode};
use tokio::sync::mpsc;

use crate::net::wire::MOST_OUT;

/// A whole answer, or a stream of events.
pub(crate) enum Reply {
    Whole(Option<Bytes>),
    Stream(mpsc::Receiver<Bytes>),
}

impl Body for Reply {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        match &mut *self {
            Self::Whole(bytes) => Poll::Ready(bytes.take().map(|b| Ok(Frame::data(b)))),
            Self::Stream(events) => events.poll_recv(cx).map(|e| e.map(|b| Ok(Frame::data(b)))),
        }
    }

    fn size_hint(&self) -> hyper::body::SizeHint {
        match self {
            Self::Whole(bytes) => {
                let length = bytes.as_ref().map_or(0, Bytes::len);
                hyper::body::SizeHint::with_exact(length as u64)
            }
            Self::Stream(_) => hyper::body::SizeHint::default(),
        }
    }
}

pub(crate) fn whole(status: StatusCode, kind: &str, body: Vec<u8>) -> Response<Reply> {
    let mut response = Response::new(Reply::Whole(Some(body.into())));
    *response.status_mut() = status;
    let kind = HeaderValue::from_str(kind)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    response.headers_mut().insert(header::CONTENT_TYPE, kind);
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub(crate) fn json(status: StatusCode, value: &impl Serialize) -> Response<Reply> {
    let body = serde_json::to_vec(value).unwrap_or_default();
    if body.is_empty() || body.len() > MOST_OUT {
        let big = AppError::new(ErrorCode::Internal, "That answer is too large to send.");
        return whole(
            StatusCode::INTERNAL_SERVER_ERROR,
            "application/json",
            serde_json::to_vec(&big).unwrap_or_default(),
        );
    }
    whole(status, "application/json", body)
}

pub(crate) fn status_of(code: ErrorCode) -> StatusCode {
    match code {
        ErrorCode::Validation => StatusCode::BAD_REQUEST,
        ErrorCode::NotFound => StatusCode::NOT_FOUND,
        ErrorCode::NotPaired => StatusCode::UNAUTHORIZED,
        ErrorCode::Prerequisite | ErrorCode::Unconfirmed => StatusCode::CONFLICT,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

pub(crate) fn error(error: &AppError) -> Response<Reply> {
    json(status_of(error.code), error)
}

pub(crate) fn removed() -> Response<Reply> {
    error(&AppError::new(
        ErrorCode::NotPaired,
        "This device was removed from your Mac.",
    ))
}

/// Something this caller may not reach. The connection is closed after it.
pub(crate) fn refused(status: StatusCode) -> Response<Reply> {
    let mut response = whole(status, "text/plain", Vec::new());
    response
        .headers_mut()
        .insert(header::CONNECTION, HeaderValue::from_static("close"));
    response
}

pub(crate) fn stream(events: mpsc::Receiver<Bytes>) -> Response<Reply> {
    let mut response = Response::new(Reply::Stream(events));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}
