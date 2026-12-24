<?php

declare(strict_types=1);

namespace Node;

use Pterodactyl\Extensions\ExtensionProvider;

final class NodeProvider extends ExtensionProvider
{
    public function boot(): void
    {
        $this->loadExtensionTranslations();
        $this->registerApiRoutes();
        $this->registerWebRoutes($this->extensionPath('routes', 'web.php'));
    }
}
