import { http } from '@pterodactyl/sdk';

const base = '/api/admin/extensions/node';

export const jobs = ['search', 'sizes', 'fetch', 'backup', 'proxy', 'motd', 'scan', 'read', 'join'] as const;
export type Job = (typeof jobs)[number];

export interface NodeRow {
    id: number;
    name: string;
    address: string;
    servers: number;
    /** Connected to a program. */
    made: boolean;
    /** Switched off here by the administrator. */
    off: Job[];
}

export interface Info {
    version: string;
    can: Partial<Record<Job, boolean>>;
    /** Switched off in the settings on the machine. */
    off: Job[];
    sandbox: boolean;
    jobs: number;
    /** Files other extensions moved out of servers. Older programs do not say it. */
    away?: { files: number; bytes: number; old_files: number; old_bytes: number; days: number };
    /** When the program was started, in seconds. */
    started?: number;
}

export interface State {
    state: 'missing' | 'fine' | 'behind' | 'old' | 'clock' | 'refused' | 'silent';
    message?: string | null;
    port?: number;
    since?: string;
    info?: Info;
    /** Ports of servers that names and doors may not lead to yet, such as 25565-25570. */
    closed?: string[];
}

/** Doors need ports of their own, and none were set aside. */
export const lacksPorts = (info: Info | undefined) => info !== undefined && info.can.motd === false && !info.off.includes('motd');

export interface Command {
    command: string;
    /** How long the code in it is still good, in seconds. */
    left: number | null;
    /** The panel has no https. */
    plain: boolean;
}

export interface All {
    newest: string;
    /** The releases carry a signature the machine can check. */
    signed: boolean;
    /** Names of the extensions that use the program. */
    users: string[];
    /** The command that takes the program off a machine. */
    remove: string;
    nodes: NodeRow[];
}

export type Extra = 'restic' | 'caddy';
/** What the command for the machine is to do. */
export type Way = 'connect' | 'update' | 'ports';

export const getNodes = async () => (await http.get<All>(base)).data;
export const getState = async (id: number) => (await http.get<State>(`${base}/${id}`)).data;
export const makeCommand = async (id: number, way: Way, extras: Extra[], from: string, plain: boolean, aside: boolean, fresh = false) => (await http.post<Command>(`${base}/${id}/command`, { connect: way === 'connect', ports: way === 'ports', aside, with: extras, from, plain, new: fresh })).data;
export const setOff = async (id: number, off: Job[]) => (await http.patch<{ off: Job[] }>(`${base}/${id}`, { off })).data;
export const clearAway = async (id: number) => (await http.delete<{ files: number; bytes: number }>(`${base}/${id}/away`)).data;
export const cut = async (id: number) => (await http.delete(`${base}/${id}`)).data;
