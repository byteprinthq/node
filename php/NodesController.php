<?php

declare(strict_types=1);

namespace Node;

use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Pterodactyl\Facades\Activity;
use Pterodactyl\Models\Node;

/** The page "Node" of the administrator. The admin routes let nobody else through. */
final class NodesController
{
    public function index(): JsonResponse
    {
        $nodes = Node::query()->withCount('servers')->orderBy('name')->get();

        return new JsonResponse([
            'newest' => Program::VERSION,
            'signed' => PairController::isSigned(),
            'jobs' => Link::JOBS,
            'users' => Users::names(),
            'remove' => "curl -fsSL '".self::panel()."/extensions/node/install.sh' | sudo sh -s -- --remove",
            'nodes' => $nodes->map(function (Node $node): array {
                $link = new Link($node);

                return ['id' => $node->id, 'name' => $node->name, 'address' => $node->fqdn, 'servers' => $node->servers_count, 'made' => $link->isMade(), 'off' => $link->off()];
            })->values(),
        ]);
    }

    /** Asks the program now. The page does this for each node on its own, so a silent one holds up nobody. */
    public function show(Node $node): JsonResponse
    {
        $link = new Link($node);
        if (! $link->isMade()) {
            return new JsonResponse(['state' => 'missing']);
        }
        $about = $link->about();
        try {
            $info = Program::on($node)->lookAgain()->info();
        } catch (Trouble $trouble) {
            // Which of the two it is only stands in the words of the program.
            $state = match (true) {
                $trouble->reason === 'old' => 'old',
                $trouble->reason === 'not_signed' && str_contains($trouble->detail, 'clocks') => 'clock',
                in_array($trouble->reason, ['not_signed', 'other_key'], true) => 'refused',
                default => 'silent',
            };

            return new JsonResponse(['state' => $state, 'message' => $trouble->getMessage(), 'port' => $about['port'], 'since' => $about['since']]);
        }

        return new JsonResponse(['state' => version_compare($info['version'], Program::VERSION, '<') ? 'behind' : 'fine', 'info' => $info, 'closed' => Ports::closed($node, $info), 'message' => empty($info['exchanged']) ? null : (new Trouble('exchanged'))->getMessage(), 'port' => $about['port'], 'since' => $about['since']]);
    }

    /**
     * One command for the machine. With a code it connects. `echo` is a part of the shell and no program, so the code
     * does not stand in the list of programs, which everybody on the machine can read. The code stays the same until it
     * is used or has run out, so a command somebody copied goes on working. Only `new` replaces it.
     */
    public function command(Request $request, Node $node): JsonResponse
    {
        $wanted = $request->validate(['connect' => ['required', 'boolean'], 'with' => ['present', 'array', 'max:2'], 'with.*' => ['string', 'distinct', 'in:restic,caddy'], 'new' => ['boolean'], 'ports' => ['boolean'], 'aside' => ['boolean'], 'plain' => ['boolean'], 'from' => ['nullable', 'string', 'max:200', new Addresses]]);
        $panel = self::panel();
        $until = null;
        $plain = ! str_starts_with($panel, 'https://');
        $options = $wanted['with'] === [] ? '' : ' --with '.implode(',', $wanted['with']);
        $script = "curl -fsSL '$panel/extensions/node/install.sh'";
        if ($wanted['connect']) {
            $live = $request->boolean('new') ? null : PairController::liveCode($node);
            if ($live === null) {
                PairController::newCode($node);
                Activity::event('node:program.code')->subject($node)->property('name', $node->name)->log();
                $live = PairController::liveCode($node) ?? throw new Trouble('failed');
            }
            [$code, $until] = $live;
            $script = "(echo pairing_code=$code; $script)";
            $options .= empty($wanted['from']) ? '' : ' --only-from '.preg_replace('~[^0-9a-fA-F.:/,]~', '', $wanted['from']);
        }
        // Connecting looks after the ports by itself.
        $ports = $request->boolean('ports') && ! $wanted['connect'];
        $options .= $ports ? ' --ports' : '';
        $options .= ($wanted['connect'] || $ports) && ! $request->boolean('aside', true) ? ' --no-motd-ports' : '';
        // Only for somebody who said yes to that. Without it the script stops by itself.
        $options .= $plain && $request->boolean('plain') ? ' --plain-http' : '';

        return new JsonResponse([
            'command' => "$script | sudo sh".($options === '' ? '' : " -s --$options"),
            // In seconds from now, so that the clock of the browser does not matter.
            'left' => $until === null ? null : max(0, $until - now()->getTimestamp()),
            'plain' => $plain,
        ]);
    }

    public function update(Request $request, Node $node): JsonResponse
    {
        $wanted = $request->validate(['off' => ['present', 'array'], 'off.*' => ['string', 'distinct', 'in:'.implode(',', Link::JOBS)]]);
        $link = new Link($node);
        $link->switchOff($wanted['off']);
        Activity::event('node:program.switch')->subject($node)->property(['name' => $node->name, 'off' => $link->off()])->log();

        return new JsonResponse(['off' => $link->off()]);
    }

    /** The panel forgets its key. The program on the machine then answers nobody. */
    public function destroy(Node $node): JsonResponse
    {
        (new Link($node))->cut();
        PairController::forgetCode($node);
        Program::on($node)->lookAgain();
        Activity::event('node:program.cut')->subject($node)->property('name', $node->name)->log();

        return new JsonResponse(status: 204);
    }

    /** Deletes what was moved away longer ago than the owner of the machine wants to keep it. */
    public function clearAway(Node $node): JsonResponse
    {
        $gone = Program::on($node)->clearAway();
        Program::on($node)->lookAgain();
        Activity::event('node:program.clear')->subject($node)->property(['name' => $node->name, 'files' => $gone['files']])->log();

        return new JsonResponse($gone);
    }

    private static function panel(): string
    {
        return rtrim(config()->string('app.url'), '/');
    }
}
