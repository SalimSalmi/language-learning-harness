import React from "react";
import ReactDOM from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createMemoryRouter, RouterProvider } from "react-router";
import { Shell } from "@/components/Shell";
import { Review } from "@/screens/Review";
import { Conversations } from "@/screens/Conversations";
import { Conversation } from "@/screens/Conversation";
import { Cards } from "@/screens/Cards";
import { ItemDetail } from "@/screens/ItemDetail";
import { Progress } from "@/screens/Progress";
import { SettingsScreen } from "@/screens/Settings";
import { Licences } from "@/screens/Licences";
import "./index.css";

// Rust is the source of truth and pushes changes as events later, so nothing goes stale on a timer.
const queryClient = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity, retry: false } } });

const router = createMemoryRouter(
  [
    {
      element: <Shell />,
      children: [
        { path: "/review", element: <Review /> },
        { path: "/conversations", element: <Conversations /> },
        { path: "/conversations/:id", element: <Conversation /> },
        { path: "/cards", element: <Cards /> },
        { path: "/cards/:id", element: <ItemDetail /> },
        { path: "/progress", element: <Progress /> },
        { path: "/settings", element: <SettingsScreen /> },
        { path: "/settings/licences", element: <Licences /> },
      ],
    },
  ],
  { initialEntries: ["/review"] },
);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  </React.StrictMode>,
);
