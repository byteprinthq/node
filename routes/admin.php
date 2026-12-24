<?php

use Illuminate\Support\Facades\Route;
use Node\NodesController;
use Pterodactyl\Http\Middleware\LanguageMiddleware;

// /api/admin/extensions/node, administrators only. The panel does not speak their language there by itself.
Route::middleware(LanguageMiddleware::class)->group(function (): void {
    Route::get('/', [NodesController::class, 'index']);
    Route::get('/{node:id}', [NodesController::class, 'show'])->whereNumber('node');
    Route::post('/{node:id}/command', [NodesController::class, 'command'])->whereNumber('node');
    Route::patch('/{node:id}', [NodesController::class, 'update'])->whereNumber('node');
    Route::delete('/{node:id}/away', [NodesController::class, 'clearAway'])->whereNumber('node');
    Route::delete('/{node:id}', [NodesController::class, 'destroy'])->whereNumber('node');
});
