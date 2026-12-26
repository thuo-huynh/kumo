import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../site.css";
import "./board.css";
import { BoardPage } from "./BoardPage";
import { findRelease } from "../release";
import { connectBoard, voterId } from "./board";

void findRelease();

const url: string = import.meta.env.VITE_SUPABASE_URL ?? "";
const root = document.getElementById("root")!;

// A build that was not told where the board is keeps the page's own words, which point to GitHub.
if (url || import.meta.env.DEV)
  createRoot(root).render(
    <StrictMode>
      <BoardPage board={connectBoard(url, import.meta.env.VITE_SUPABASE_KEY ?? "", voterId())} />
    </StrictMode>,
  );
