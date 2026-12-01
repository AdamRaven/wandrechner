import { usePath } from "./router";
import DashboardPage from "./pages/Dashboard";
import ProjectPage from "./pages/Project";

export default function App() {
  const path = usePath();
  if (path.startsWith("/project/")) return <ProjectPage key={path} />;
  return <DashboardPage />;
}
