// In the application, Radix portals share the themed document body.
import { createContext, useContext } from "react"
export const Theme = createContext<"dark" | "light">("light")
export const useShadcnTheme = () => useContext(Theme)
export const useShadcnPortalContainer = () => document.body
