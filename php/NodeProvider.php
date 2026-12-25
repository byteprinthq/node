<?php

declare(strict_types=1);

namespace Node;

use Pterodactyl\Extensions\ExtensionProvider;

final class NodeProvider extends ExtensionProvider
{
    public function boot(): void
    {
        $this->loadExtensionTranslations();
        // Only for our own addresses: routes nobody asks for make every page of the panel slower.
        if (OwnRoutes::needed($this->id())) {
            $this->registerApiRoutes();
            $this->registerWebRoutes($this->extensionPath('routes', 'web.php'));
        }
    }
}
