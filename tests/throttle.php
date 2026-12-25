<?php

// The routes a machine asks have counters of their own. Without a name, Laravel counts an address once for every route of every extension, so
// questions of one use up the limit of another. In the panel's container: php throttle.php

use Illuminate\Contracts\Http\Kernel;
use Illuminate\Http\Request;

require '/app/vendor/autoload.php';
$app = require '/app/bootstrap/app.php';
$kernel = $app->make(Kernel::class);
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
config(['cache.limiter' => 'array']);
$app->forgetInstance(Illuminate\Cache\RateLimiter::class);
$ask = fn (string $how, string $path): int => $kernel->handle(Request::create("/extensions/node$path", $how, server: ['REMOTE_ADDR' => '203.0.113.9', 'HTTP_ACCEPT' => 'application/json']))->getStatusCode();
$wrong = 0;
$is = function (string $what, bool $right, int $code) use (&$wrong): void {
    $wrong += $right ? 0 : 1;
    echo ($right ? 'right' : 'WRONG')." $what ($code)\n";
};
for ($i = 0; $i < 31; $i++) {
    $code = $ask('POST', '/door');
}
$is('31 questions of doors are within their own limit', $code !== 429, $code);
$code = $ask('GET', '/install.sh');
$is('and the install script still answers that address', $code !== 429, $code);
for ($i = 0; $i < 30; $i++) {
    $code = $ask('GET', '/install.sh');
}
$is('the install script has its limit', $code === 429, $code);
$code = $ask('POST', '/door');
$is('and a door still asks', $code !== 429, $code);
exit($wrong ? 1 : 0);
