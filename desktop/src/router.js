// Minimal hash router replacing next/navigation for the desktop app.
import { useEffect, useMemo, useState } from "react";

const currentPath = () => window.location.hash.slice(1) || "/dashboard";

export function usePath() {
  const [path, setPath] = useState(currentPath);
  useEffect(() => {
    const onChange = () => setPath(currentPath());
    window.addEventListener("hashchange", onChange);
    return () => window.removeEventListener("hashchange", onChange);
  }, []);
  return path;
}

const router = {
  push: (path) => {
    window.location.hash = path;
    window.scrollTo(0, 0);
  },
};

export function useRouter() {
  return router;
}

export function useParams() {
  const path = usePath();
  const id = path.match(/^\/project\/([^/]+)/)?.[1];
  return useMemo(() => ({ id }), [id]);
}

// Login was removed: the desktop app is always "authenticated".
const session = { data: null, status: "authenticated" };
export function useSession() {
  return session;
}
