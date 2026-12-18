/** Stand-in for a workspace that isn't built yet. */
const Placeholder = ({ title }: { title: string }) => (
	<section className="glass panel">
		<h1 className="panel-title">{title}</h1>
		<p className="muted">Coming next.</p>
	</section>
)

export default Placeholder
