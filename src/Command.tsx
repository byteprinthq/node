/** A command for the machine, to be read and copied as a whole. */
export default function Command({ text, waits = false }: { text: string; waits?: boolean }) {
    return (
        <pre dir='ltr' aria-busy={waits} className={`node-command node:max-h-40 node:overflow-auto node:rounded-md node:border node:border-border node:bg-background node:p-3 node:text-left node:font-mono node:text-xs node:break-all node:whitespace-pre-wrap node:select-all ${waits ? 'node:opacity-50' : ''}`}>
            {text}
        </pre>
    );
}
