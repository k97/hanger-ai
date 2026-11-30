import posthog, { isPostHogConfigured } from "./posthog";
import "./instrument";

import React, { lazy, Suspense } from "react";
import ReactDOM from "react-dom/client";
import { reactErrorHandler } from "@sentry/react";
import App from "./App";
import BrandSprite from "./components/BrandSprite";
import "./styles/index.css";
import { bootTheme } from "./utils/themeBoot";

// Before React renders: the saved appearance reaches the window's material and the page at the first
// paint, not after App has read the store (a light choice on a dark system flashed dark).
bootTheme();

// Agentation, the annotation toolbar for agent feedback (Karthik, 2026-11-25).
// It ships in dev builds only, like the design-system page: behind this
// build-time constant the dynamic import is dead in production, so Vite emits
// no chunk for it. No `endpoint` prop, so nothing leaves the webview; notes
// are copied out by hand.
const Agentation = import.meta.env.DEV
  ? lazy(() => import("agentation").then((m) => ({ default: m.Agentation })))
  : null;

const sentryErrorHandler = reactErrorHandler();

const reportReactError = (error: unknown, errorInfo: React.ErrorInfo) => {
  if (isPostHogConfigured) {
    posthog.captureException(error);
  }

  sentryErrorHandler(error, errorInfo);
};

ReactDOM.createRoot(document.getElementById("root")!, {
  onUncaughtError: reportReactError,
  onCaughtError: reportReactError,
  onRecoverableError: reportReactError,
}).render(
  <React.StrictMode>
    {/* Sits beside App, not inside it: App early-returns for the loading and
        onboarding trees, and every <use href="#brand-…"> must resolve on
        every screen. */}
    <BrandSprite />
    <App />
    {Agentation ? (
      <Suspense fallback={null}>
        <Agentation />
      </Suspense>
    ) : null}
  </React.StrictMode>
);
