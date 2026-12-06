//! Sign-in screen: API token or username and password.

use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api::{Auth, Client};
use crate::storage::{self, Session};

#[component]
pub fn Login(signed_in: RwSignal<Option<Session>>) -> impl IntoView {
    let use_token = RwSignal::new(true);
    let token = RwSignal::new(String::new());
    let user = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);

    let submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        let auth = if use_token.get_untracked() {
            Auth::Token(token.get_untracked().trim().to_owned())
        } else if let Some(auth) =
            Auth::basic(user.get_untracked().trim(), &password.get_untracked())
        {
            auth
        } else {
            error.set(Some(
                "Username or password has unsupported characters; use an API token.".into(),
            ));
            return;
        };
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            match Client::new(auth.clone()).me().await {
                Ok(me) => {
                    let s = Session {
                        auth,
                        user_id: me.id,
                    };
                    storage::save_session(&s);
                    signed_in.set(Some(s));
                }
                Err(e) => {
                    error.set(Some(e.to_string()));
                    busy.set(false);
                }
            }
        });
    };

    view! {
        <div class="login">
            <form class="login-card" on:submit=submit>
                <img class="login-logo" src="icons/icon.svg" alt="" width="56" height="56" />
                <h1>"miniflept"</h1>
                <p class="muted">"Sign in to your Miniflux server"</p>
                <div class="seg wide" role="tablist">
                    <button
                        type="button"
                        class:active=use_token
                        on:click=move |_| use_token.set(true)
                    >
                        "API token"
                    </button>
                    <button
                        type="button"
                        class:active=move || !use_token.get()
                        on:click=move |_| use_token.set(false)
                    >
                        "Password"
                    </button>
                </div>
                <Show
                    when=move || use_token.get()
                    fallback=move || {
                        view! {
                            <label>
                                "Username"
                                <input type="text" autocomplete="username" required bind:value=user />
                            </label>
                            <label>
                                "Password"
                                <input
                                    type="password"
                                    autocomplete="current-password"
                                    required
                                    bind:value=password
                                />
                            </label>
                        }
                    }
                >
                    <label>
                        "API token"
                        <input type="password" autocomplete="off" required bind:value=token />
                        <small class="muted">"Miniflux → Settings → API Keys"</small>
                    </label>
                </Show>
                {move || error.get().map(|e| view! { <p class="error">{e}</p> })}
                <button class="primary" type="submit" disabled=busy>
                    {move || if busy.get() { "Signing in…" } else { "Sign in" }}
                </button>
            </form>
        </div>
    }
}
