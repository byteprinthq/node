<?php

use Illuminate\Support\Facades\Route;
use Node\DoorController;
use Node\PairController;

// /extensions/node, open to everybody: a machine asks here before the panel knows it. No session, no cookies.
Route::withoutMiddleware('web')->middleware('throttle:30,1')->group(function (): void {
    Route::get('/install.sh', [PairController::class, 'script']);
    Route::get('/program/{kind}', [PairController::class, 'program']);
    Route::post('/pair', [PairController::class, 'pair']);
    // Only for a program that is paired: the question is signed.
    Route::post('/ports', [PairController::class, 'ports']);
});

// A paired program asks what a door says now. Each door limits itself to three questions a second; the signature is checked first.
Route::withoutMiddleware('web')->middleware('throttle:3000,1')->post('/door', [DoorController::class, 'answer']);
