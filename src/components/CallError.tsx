import type { ReactNode } from "react";
import { Link } from "react-router";

export const SettingsLink = ({ children }: { children: ReactNode }) => (
  <Link to="/settings" className="text-brand hover:underline">
    {children}
  </Link>
);

/** A failed call, shown where it happened, with the way to fix the model. Nothing falls back. */
export function CallError({ error }: { error: unknown }) {
  return (
    <p className="text-sm text-destructive">
      {String(error)} · <SettingsLink>Models in Settings</SettingsLink>
    </p>
  );
}
