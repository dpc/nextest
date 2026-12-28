// Copyright (c) The nextest Contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Helper functions for user configuration resolution.

use super::elements::{
    CompiledRecordOverride, CompiledUiOverride, PagerSetting, RecordOverrideData, UiOverrideData,
};
#[cfg(test)]
use super::imp::DefaultUserConfig;
use std::env;
use target_spec::Platform;
#[cfg(test)]
use target_spec::TargetSpec;

/// The environment variables that can select a pager.
#[derive(Default)]
pub(super) struct PagerEnvironment {
    /// Nextest-specific pager override.
    nextest_pager: Option<String>,
    /// General pager fallback.
    pager: Option<String>,
}

impl PagerEnvironment {
    /// Reads the pager environment variables, ignoring non-Unicode values.
    pub(super) fn from_env() -> Self {
        Self {
            nextest_pager: env::var("NEXTEST_PAGER").ok(),
            pager: env::var("PAGER").ok(),
        }
    }

    /// Selects the pager for both early help and fully parsed commands.
    pub(super) fn resolve(
        &self,
        default_value: &PagerSetting,
        default_overrides: &[CompiledUiOverride],
        user_value: Option<&PagerSetting>,
        user_overrides: &[CompiledUiOverride],
        build_target: &Platform,
    ) -> PagerSetting {
        // Unlike other UI settings, an explicit pager takes precedence over
        // platform defaults (such as the builtin pager on Windows).
        self.nextest_pager
            .as_deref()
            .and_then(PagerSetting::from_env_value)
            .or_else(|| {
                user_overrides
                    .iter()
                    .filter(|entry| entry.matches(build_target))
                    .find_map(|entry| entry.data().pager())
                    .or(user_value)
                    .cloned()
            })
            .or_else(|| self.pager.as_deref().and_then(PagerSetting::from_env_value))
            .unwrap_or_else(|| {
                resolve_ui_setting(
                    default_value,
                    default_overrides,
                    None,
                    &[],
                    build_target,
                    UiOverrideData::pager,
                )
            })
    }
}

/// Resolves a single setting using the standard priority order.
pub(crate) fn resolve_ui_setting<T: Clone>(
    default_value: &T,
    default_overrides: &[CompiledUiOverride],
    user_value: Option<&T>,
    user_overrides: &[CompiledUiOverride],
    build_target: &Platform,
    get_override: impl Fn(&UiOverrideData) -> Option<&T>,
) -> T {
    // 1. User overrides (first match).
    for override_ in user_overrides {
        if override_.matches(build_target)
            && let Some(v) = get_override(override_.data())
        {
            return v.clone();
        }
    }

    // 2. Default overrides (first match).
    for override_ in default_overrides {
        if override_.matches(build_target)
            && let Some(v) = get_override(override_.data())
        {
            return v.clone();
        }
    }

    // 3. User base config.
    if let Some(v) = user_value {
        return v.clone();
    }

    // 4. Default base config.
    default_value.clone()
}

/// Resolves a single record setting using the standard priority order.
pub(crate) fn resolve_record_setting<T: Clone>(
    default_value: &T,
    default_overrides: &[CompiledRecordOverride],
    user_value: Option<&T>,
    user_overrides: &[CompiledRecordOverride],
    build_target: &Platform,
    get_override: impl Fn(&RecordOverrideData) -> Option<&T>,
) -> T {
    // 1. User overrides (first match).
    for override_ in user_overrides {
        if override_.matches(build_target)
            && let Some(v) = get_override(override_.data())
        {
            return v.clone();
        }
    }

    // 2. Default overrides (first match).
    for override_ in default_overrides {
        if override_.matches(build_target)
            && let Some(v) = get_override(override_.data())
        {
            return v.clone();
        }
    }

    // 3. User base config.
    if let Some(v) = user_value {
        return v.clone();
    }

    // 4. Default base config.
    default_value.clone()
}

#[test]
fn test_pager_precedence() {
    let config = DefaultUserConfig::from_embedded();
    let build_target = Platform::build_target().unwrap();
    let user_pager = PagerSetting::from_env_value("user-pager").unwrap();
    let make_override = |platform, pager| {
        CompiledUiOverride::new(
            TargetSpec::new(platform).unwrap(),
            toml::from_str(&format!("pager = {pager:?}")).unwrap(),
        )
    };
    let platform_defaults = [make_override("cfg(all())", ":builtin")];
    let user_overrides = [
        make_override("cfg(any())", "non-matching"),
        make_override("cfg(all())", "override"),
    ];
    for (nextest_pager, pager, user, overrides, expected) in [
        (
            Some(r#"nextest-pager "two words""#),
            Some("fallback"),
            Some(&user_pager),
            &user_overrides[..],
            r#"nextest-pager "two words""#,
        ),
        (
            None,
            Some("fallback"),
            Some(&user_pager),
            &user_overrides[..],
            "override",
        ),
        (None, Some("fallback"), Some(&user_pager), &[], "user-pager"),
        (Some(" "), Some("fallback"), None, &[], "fallback"),
        (Some("'"), Some("fallback"), None, &[], "fallback"),
        (None, None, None, &[], ":builtin"),
    ] {
        let env = PagerEnvironment {
            nextest_pager: nextest_pager.map(str::to_owned),
            pager: pager.map(str::to_owned),
        };
        let actual = env.resolve(
            &config.ui.pager,
            &platform_defaults,
            user,
            overrides,
            &build_target,
        );
        // Parse the expected command through the user-config parser.
        let expected: toml::Table = toml::from_str(&format!("pager = {expected:?}")).unwrap();
        let expected: PagerSetting = expected["pager"].clone().try_into().unwrap();
        assert_eq!(
            actual, expected,
            "NEXTEST_PAGER={nextest_pager:?}, PAGER={pager:?}"
        );
    }
}
