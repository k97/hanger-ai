/// <reference types="vite/client" />
import * as Sentry from "@sentry/react";

const sentryDsn = import.meta.env.VITE_SENTRY_DSN;

if (sentryDsn) {
  Sentry.init({
    dsn: sentryDsn,
    dataCollection: {
      // No HTTP bodies: a Tauri invoke is a fetch POST, and set_ai_key's body is an API key. The 10.78 browser
      // bundle reads no body setting today; this keeps a later upgrade from starting to.
      // https://docs.sentry.io/platforms/javascript/guides/react/configuration/options/#dataCollection
      httpBodies: [],
    },
    integrations: [
      Sentry.browserTracingIntegration(),
      Sentry.replayIntegration()
    ],
    // Tracing
    tracesSampleRate: 1.0, // Capture 100% of the transactions
    tracePropagationTargets: ["localhost"],
    // Session Replay
    replaysSessionSampleRate: 0.1,
    replaysOnErrorSampleRate: 1.0,
    enableLogs: true
  });
}
