import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import SettingsSection from "../SettingsSection";
import SettingsGroup from "../SettingsGroup";
import SettingsRow from "../SettingsRow";
import { rowMonoClass } from "../typeRoles";

export default function AboutSection() {
  const [version, setVersion] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    // A failed read leaves the row undrawn: no row, no message.
    getVersion()
      .then((v) => live && setVersion(v))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, []);
  return (
    <SettingsSection title="About">
      {version && (
        <SettingsGroup>
          <SettingsRow label="Version">
            <span className={rowMonoClass}>{version}</span>
          </SettingsRow>
        </SettingsGroup>
      )}
    </SettingsSection>
  );
}
