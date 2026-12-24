import { Switch, toast } from '@pterodactyl/sdk';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { type Info, type Job, jobs, type NodeRow, setOff } from './api';
import { useWords } from './words';

/** What this node does for other extensions. A switch that cannot do anything says why. */
export default function Jobs({ node, info }: { node: NodeRow; info: Info }) {
    const { t, problem } = useWords();
    const client = useQueryClient();
    const change = useMutation({
        mutationFn: (off: Job[]) => setOff(node.id, off),
        onError: (error) => toast.error(problem(error)),
        onSettled: () => client.invalidateQueries({ queryKey: ['node', 'all'] }),
    });
    const off = change.isPending ? change.variables : node.off;

    return (
        <ul className='node-jobs node:mt-4 node:grid node:gap-x-8 node:gap-y-3 node:border-t node:border-border node:pt-4 node:sm:grid-cols-2'>
            {jobs.filter((job) => job in info.can).map((job) => {
                const locked = info.off.includes(job);
                const there = info.can[job] === true;
                return (
                    <li key={job} className='node-job node:flex node:min-h-10 node:items-center'>
                        <Switch
                            className='node:w-full'
                            controlPosition='end'
                            label={t(`job.${job}`)}
                            description={locked ? t('off_there') : there ? t(`job_about.${job}`) : t(`job_needs.${job}`)}
                            checked={there && !locked && !off.includes(job)}
                            disabled={locked || !there || change.isPending}
                            onChange={(on) => change.mutate(on ? off.filter((other) => other !== job) : [...off, job])}
                        />
                    </li>
                );
            })}
        </ul>
    );
}
