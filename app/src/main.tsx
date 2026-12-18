import { QueryClient, QueryClientProvider } from "@tanstack/react-query"
import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { BrowserRouter } from "react-router-dom"
import "./styles/theme.css"
import "./styles/ui.css"
import App from "./App.tsx"
import { NotificationProvider } from "./providers/NotificationProvider.tsx"
import { ThemeProvider } from "./providers/ThemeProvider.tsx"
import { WalletProvider } from "./providers/WalletProvider.tsx"

const queryClient = new QueryClient({
	defaultOptions: {
		queries: {
			refetchOnWindowFocus: false,
			retry: false,
		},
	},
})

createRoot(document.getElementById("root") as HTMLElement).render(
	<StrictMode>
		<ThemeProvider>
			<NotificationProvider>
				<QueryClientProvider client={queryClient}>
					<WalletProvider>
						<BrowserRouter>
							<App />
						</BrowserRouter>
					</WalletProvider>
				</QueryClientProvider>
			</NotificationProvider>
		</ThemeProvider>
	</StrictMode>,
)
