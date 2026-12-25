//! The view of `system webhooks test`.

use bazarr_catalog::NoArgs;
use bazarr_catalog::ops::system;
use bazarr_core::models::{AsSent, WebhookTestResult};

use crate::output;
use crate::output::Outcome;
use crate::views::View;

const WEBHOOK_TEST_HEADERS: [&str; 2] = ["Success", "Message"];

/// A failed test still prints the response before the error line.
impl View for system::TestSystemWebhook {
    fn outcome(output: AsSent<WebhookTestResult>, _params: &NoArgs) -> Outcome {
        let success = output.success == Some(true);
        Outcome::Webhook {
            detail: Box::new(Outcome::detail(
                output,
                |result| (WEBHOOK_TEST_HEADERS, webhook_test_row(result)),
                |result, _| webhook_test_line(result),
            )),
            success,
        }
    }
}

fn webhook_test_row(result: &WebhookTestResult) -> Vec<String> {
    vec![
        output::bool_label(result.success).to_string(),
        output::cell(result.message.as_ref()),
    ]
}

fn webhook_test_line(result: &WebhookTestResult) -> String {
    let message = output::cell(result.message.as_ref());
    if result.success == Some(true) {
        format!("Webhook test succeeded: {message}")
    } else {
        format!("Webhook test failed: {message}")
    }
}
