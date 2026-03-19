use gimi_core::ExecutionContext;
use std::collections::HashMap;

/// Interpolate all `${...}` expressions in a template string.
///
/// Supported patterns:
/// - `${variable_name}` — resolved from context variables, then env vars
/// - `${secrets.NAME}` — resolved from context secrets
/// - `${env.NAME}` — resolved from environment variables
/// - `${GIMI_*}` — resolved from built-in variables
///
/// Unknown variables are left as-is (no error) to support deferred resolution.
pub fn interpolate(template: &str, ctx: &ExecutionContext) -> String {
    let mut result = String::with_capacity(template.len());
    let mut chars = template.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '$' && chars.peek() == Some(&'{') {
            chars.next(); // consume '{'
            let mut var_name = String::new();
            let mut found_close = false;

            for ch in chars.by_ref() {
                if ch == '}' {
                    found_close = true;
                    break;
                }
                var_name.push(ch);
            }

            if !found_close {
                // Malformed expression — emit as-is
                result.push_str("${");
                result.push_str(&var_name);
                continue;
            }

            if let Some(value) = resolve_variable(&var_name, ctx) {
                result.push_str(&value);
            } else {
                // Leave unresolved variables as-is
                result.push_str("${");
                result.push_str(&var_name);
                result.push('}');
            }
        } else {
            result.push(ch);
        }
    }

    result
}

/// Resolve a single variable reference.
fn resolve_variable(name: &str, ctx: &ExecutionContext) -> Option<String> {
    // secrets.NAME
    if let Some(secret_name) = name.strip_prefix("secrets.") {
        return ctx.secrets.get(secret_name).cloned();
    }

    // env.NAME
    if let Some(env_name) = name.strip_prefix("env.") {
        return ctx.env_vars.get(env_name).cloned();
    }

    // Direct lookup through context resolution chain
    ctx.resolve(name).map(|s| s.to_string())
}

/// Interpolate all string values in a HashMap.
pub fn interpolate_map(
    map: &HashMap<String, String>,
    ctx: &ExecutionContext,
) -> HashMap<String, String> {
    map.iter()
        .map(|(k, v)| (k.clone(), interpolate(v, ctx)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ctx() -> ExecutionContext {
        let mut ctx = ExecutionContext::new(
            "test-run-123".to_string(),
            std::path::PathBuf::from("."),
        );
        ctx.variables
            .insert("app_name".to_string(), "boutique".to_string());
        ctx.variables
            .insert("docker_tag".to_string(), "abc1234".to_string());
        ctx.secrets
            .insert("DOCKER_PASSWORD".to_string(), "s3cret".to_string());
        ctx.env_vars
            .insert("HOME".to_string(), "/home/user".to_string());
        ctx.builtins
            .insert("GIMI_RUN_ID".to_string(), "test-run-123".to_string());
        ctx
    }

    #[test]
    fn interpolate_simple_variable() {
        let ctx = make_ctx();
        assert_eq!(interpolate("hello ${app_name}", &ctx), "hello boutique");
    }

    #[test]
    fn interpolate_secret() {
        let ctx = make_ctx();
        assert_eq!(
            interpolate("pass=${secrets.DOCKER_PASSWORD}", &ctx),
            "pass=s3cret"
        );
    }

    #[test]
    fn interpolate_env() {
        let ctx = make_ctx();
        assert_eq!(interpolate("${env.HOME}/bin", &ctx), "/home/user/bin");
    }

    #[test]
    fn interpolate_builtin() {
        let ctx = make_ctx();
        assert_eq!(
            interpolate("run: ${GIMI_RUN_ID}", &ctx),
            "run: test-run-123"
        );
    }

    #[test]
    fn interpolate_multiple() {
        let ctx = make_ctx();
        assert_eq!(
            interpolate("${app_name}:${docker_tag}", &ctx),
            "boutique:abc1234"
        );
    }

    #[test]
    fn unresolved_variable_left_as_is() {
        let ctx = make_ctx();
        assert_eq!(
            interpolate("${unknown_var}", &ctx),
            "${unknown_var}"
        );
    }

    #[test]
    fn no_variables_passthrough() {
        let ctx = make_ctx();
        assert_eq!(interpolate("plain text", &ctx), "plain text");
    }
}
