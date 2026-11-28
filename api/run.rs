use http_body_util::BodyExt;
use serde::Deserialize;
use serde_json::{json, Value};
use vercel_runtime::{run, service_fn, Body, Error, Request, Response, StatusCode};

#[derive(Deserialize)]
struct RunRequest {
    code: String,
}

fn format_number(number: f64) -> String {
    if number.fract() == 0.0 {
        format!("{}", number as i64)
    } else {
        number.to_string()
    }
}

fn execute_luskoll(code: &str) -> Result<String, String> {
    let lines: Vec<&str> = code
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();

    if lines.len() < 3 {
        return Err("Incomplete Luskoll program.".into());
    }

    if lines[0] != "luskoll" {
        return Err("A Luskoll program must begin with 'luskoll'.".into());
    }

    if lines[1] != "pro_" {
        return Err("Expected 'pro_' after 'luskoll'.".into());
    }

    if lines.last() != Some(&"endr") {
        return Err("A Luskoll program must end with 'endr'.".into());
    }

    let mut output = Vec::new();

    for (index, line) in lines[2..lines.len() - 1].iter().enumerate() {
        if let Some(message) = line.strip_prefix("show") {
            let message = message.trim();

            if let Some(text) = message
                .strip_prefix("_[")
                .and_then(|s| s.strip_suffix("]_"))
            {
                output.push(text.to_string());
            } else {
                return Err(format!(
                    "Line {}: expected show _[text]_.",
                    index + 3
                ));
            }
        } else if let Some(expression) = line.strip_prefix("luskshow") {
            let expression = expression.trim();

            if expression.is_empty() {
                return Err(format!("Line {}: missing expression.", index + 3));
            }

            let result = meval::eval_str(expression)
                .map_err(|_| format!("Line {}: invalid mathematical expression.", index + 3))?;

            output.push(format_number(result));
        } else {
            return Err(format!(
                "Line {}: unknown Luskoll command.",
                index + 3
            ));
        }
    }

    Ok(output.join("\n"))
}

async fn handler(req: Request) -> Result<Response<Body>, Error> {
    if req.method() != "POST" {
        return Ok(Response::builder()
            .status(StatusCode::METHOD_NOT_ALLOWED)
            .header("Content-Type", "application/json")
            .body(Body::Text(
                json!({"success": false, "error": "Use POST to run a program."}).to_string()
            ))?);
    }

    let body = req.into_body().collect().await?.to_bytes();

    let request: RunRequest = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => {
            return Ok(Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .header("Content-Type", "application/json")
                .body(Body::Text(
                    json!({"success": false, "error": "Invalid JSON request."}).to_string()
                ))?);
        }
    };

    if request.code.len() > 32_000 {
        return Ok(Response::builder()
            .status(StatusCode::PAYLOAD_TOO_LARGE)
            .header("Content-Type", "application/json")
            .body(Body::Text(
                json!({"success": false, "error": "Program is too large."}).to_string()
            ))?);
    }

    let result = execute_luskoll(&request.code);

    let response: Value = match result {
        Ok(output) => json!({
            "success": true,
            "output": output
        }),
        Err(error) => json!({
            "success": false,
            "error": error
        }),
    };

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "application/json")
        .body(Body::Text(response.to_string()))?)
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    run(service_fn(handler)).await
}
