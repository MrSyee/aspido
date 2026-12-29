import { useCallback, useEffect, useMemo, useState } from "react";
import { listSessions } from "../../api/sessions";
import type { SessionList } from "../../api/sessions";
import { REFRESH_INTERVAL_MS, createSingleFlight } from "../../refresh";
import { SessionsView, initialFilters } from "./view";
import type { SessionFilters } from "./view";

export function SessionsScreen() {
  const [data, setData] = useState<SessionList | null>(null);
  const [filters, setFilters] = useState<SessionFilters>(initialFilters);
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const [error, setError] = useState(false);
  const [now, setNow] = useState(() => Date.now());
  const refresh = useMemo(
    () =>
      createSingleFlight(async () => {
        try {
          const next = await listSessions();
          setData(next);
          setNow(Date.now());
          setError(false);
        } catch {
          setError(true);
        }
      }),
    [],
  );

  useEffect(() => {
    void refresh();
    const interval = window.setInterval(() => void refresh(), REFRESH_INTERVAL_MS);
    const onFocus = () => void refresh();
    window.addEventListener("focus", onFocus);
    return () => {
      window.clearInterval(interval);
      window.removeEventListener("focus", onFocus);
    };
  }, [refresh]);

  const toggle = useCallback((id: string) => {
    setExpanded((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }, []);

  return (
    <SessionsView
      data={data}
      error={error}
      filters={filters}
      expanded={expanded}
      now={now}
      onFiltersChange={setFilters}
      onToggle={toggle}
    />
  );
}
