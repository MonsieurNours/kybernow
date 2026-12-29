<!-- L'ordinateur se prépare : une lumière qui passe, sans promettre de durée. -->
<i aria-hidden="true"></i>

<style>
  i {
    display: block;
    width: min(300px, 100%);
    height: 8px;
    margin-top: 28px;
    border-radius: 2px;
    background: linear-gradient(90deg, var(--kn-accent) 40%, var(--kn-line) 0);
    background-size: 250% 100%;
    animation: pass 1.3s linear infinite;
  }
  @keyframes pass {
    from {
      background-position: 140% 0;
    }
    to {
      background-position: -30% 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    i {
      animation: none;
    }
  }
</style>
