import { useEffect, useState } from "react";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";

/** Whether the system blurs what is behind the window. Asked again each time
 * the window comes up, since that can be switched off in the system. */
export function useGlass(): boolean {
  const { theme } = useSettings();
  const [glass, setGlass] = useState(false);
  useEffect(() => {
    let current = true;
    const put = () =>
      void api
        .assistantGlass(theme === "system" ? null : theme === "dark")
        .catch(() => false)
        .then((there) => {
          if (current) setGlass(there);
        });
    put();
    window.addEventListener("focus", put);
    return () => {
      current = false;
      window.removeEventListener("focus", put);
    };
  }, [theme]);
  return glass;
}
