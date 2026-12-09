public class ff : MarshalByRefObject
{
	protected internal bool a;

	private ListDictionary m_b;

	private he m_c;

	private he m_d;

	private he m_e;

	private he m_f;

	private fa m_g;

	private eq m_h;

	private dk m_i;

	private eq m_j;

	private hq m_k;

	private jj m_l;

	private ba m_m;

	private fx m_n;

	private gx m_o;

	private hd m_p;

	private ez m_q;

	private cd m_r;

	private EventHandler m_s;

	private et m_t;

	private l2 m_u;

	private c5 m_v;

	public ff()
	{
		bool flag = false;
		for (int num = 0; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] == null && !flag)
			{
				l7.k[num] = this;
				flag = true;
			}
		}
		if (flag)
		{
		}
	}

	~ff()
	{
		int num = 0;
		for (; num <= l7.k.Length - 1; num++)
		{
			if (l7.k[num] == this)
			{
				l7.k[num] = null;
			}
		}
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void f(he A_0)
	{
		this.m_c = (he)Delegate.Combine(this.m_c, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void g(he A_0)
	{
		this.m_c = (he)Delegate.Remove(this.m_c, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void h(he A_0)
	{
		this.m_d = (he)Delegate.Combine(this.m_d, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void e(he A_0)
	{
		this.m_d = (he)Delegate.Remove(this.m_d, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(he A_0)
	{
		this.m_e = (he)Delegate.Combine(this.m_e, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void d(he A_0)
	{
		this.m_e = (he)Delegate.Remove(this.m_e, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(he A_0)
	{
		this.m_f = (he)Delegate.Combine(this.m_f, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void c(he A_0)
	{
		this.m_f = (he)Delegate.Remove(this.m_f, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(fa A_0)
	{
		this.m_g = (fa)Delegate.Combine(this.m_g, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(fa A_0)
	{
		this.m_g = (fa)Delegate.Remove(this.m_g, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void d(eq A_0)
	{
		this.m_h = (eq)Delegate.Combine(this.m_h, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void c(eq A_0)
	{
		this.m_h = (eq)Delegate.Remove(this.m_h, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(dk A_0)
	{
		this.m_i = (dk)Delegate.Combine(this.m_i, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(dk A_0)
	{
		this.m_i = (dk)Delegate.Remove(this.m_i, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(eq A_0)
	{
		this.m_j = (eq)Delegate.Combine(this.m_j, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(eq A_0)
	{
		this.m_j = (eq)Delegate.Remove(this.m_j, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(hq A_0)
	{
		this.m_k = (hq)Delegate.Combine(this.m_k, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(hq A_0)
	{
		this.m_k = (hq)Delegate.Remove(this.m_k, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(jj A_0)
	{
		this.m_l = (jj)Delegate.Combine(this.m_l, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(jj A_0)
	{
		this.m_l = (jj)Delegate.Remove(this.m_l, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(ba A_0)
	{
		this.m_m = (ba)Delegate.Combine(this.m_m, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(ba A_0)
	{
		this.m_m = (ba)Delegate.Remove(this.m_m, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(fx A_0)
	{
		this.m_n = (fx)Delegate.Combine(this.m_n, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(fx A_0)
	{
		this.m_n = (fx)Delegate.Remove(this.m_n, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(gx A_0)
	{
		this.m_o = (gx)Delegate.Combine(this.m_o, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(gx A_0)
	{
		this.m_o = (gx)Delegate.Remove(this.m_o, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(hd A_0)
	{
		this.m_p = (hd)Delegate.Combine(this.m_p, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(hd A_0)
	{
		this.m_p = (hd)Delegate.Remove(this.m_p, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(ez A_0)
	{
		this.m_q = (ez)Delegate.Combine(this.m_q, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(ez A_0)
	{
		this.m_q = (ez)Delegate.Remove(this.m_q, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(cd A_0)
	{
		this.m_r = (cd)Delegate.Combine(this.m_r, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(cd A_0)
	{
		this.m_r = (cd)Delegate.Remove(this.m_r, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(EventHandler A_0)
	{
		this.m_s = (EventHandler)Delegate.Combine(this.m_s, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(EventHandler A_0)
	{
		this.m_s = (EventHandler)Delegate.Remove(this.m_s, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(et A_0)
	{
		this.m_t = (et)Delegate.Combine(this.m_t, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(et A_0)
	{
		this.m_t = (et)Delegate.Remove(this.m_t, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(l2 A_0)
	{
		this.m_u = (l2)Delegate.Combine(this.m_u, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(l2 A_0)
	{
		this.m_u = (l2)Delegate.Remove(this.m_u, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void b(c5 A_0)
	{
		this.m_v = (c5)Delegate.Combine(this.m_v, A_0);
	}

	[MethodImpl(MethodImplOptions.Synchronized)]
	[SpecialName]
	public void a(c5 A_0)
	{
		this.m_v = (c5)Delegate.Remove(this.m_v, A_0);
	}

	public virtual object l()
	{
		return null;
	}

	public virtual void k(byte[] A_0)
	{
		if (this.m_v != null)
		{
			this.m_v(A_0);
		}
	}

	public virtual void a(byte[] A_0, byte A_1, string A_2, string A_3)
	{
		if (this.m_u != null)
		{
			this.m_u(A_0, A_1, A_2, A_3);
		}
	}

	public virtual void a(int A_0, object A_1)
	{
		if (this.m_t != null)
		{
			this.m_t(A_0, A_1);
		}
	}

	public virtual void j()
	{
		if (this.m_s != null)
		{
			this.m_s(this, null);
		}
	}

	public virtual void h(e7 A_0)
	{
		if (this.m_c != null)
		{
			this.m_c(A_0);
		}
	}

	public virtual void d(e7 A_0)
	{
		if (this.m_d != null)
		{
			this.m_d(A_0);
		}
	}

	public virtual void a(e7 A_0)
	{
		if (this.m_e != null)
		{
			this.m_e(A_0);
		}
	}

	public virtual void f(e7 A_0)
	{
		if (this.m_f != null)
		{
			this.m_f(A_0);
		}
	}

	public virtual void a(j5 A_0, byte[] A_1)
	{
		if (this.m_g != null)
		{
			this.m_g(A_0, A_1);
		}
	}

	public virtual void a(ArrayList A_0, int A_1)
	{
		if (this.m_i != null)
		{
			this.m_i(A_0, A_1);
		}
	}

	public virtual void e(jq A_0, int A_1)
	{
		if (this.m_h != null)
		{
			this.m_h(A_0, A_1);
		}
	}

	public virtual void e(int A_0)
	{
		if (this.m_n != null)
		{
			this.m_n(A_0);
		}
	}

	public virtual void c(jq A_0, int A_1)
	{
		if (this.m_j != null)
		{
			this.m_j(A_0, A_1);
		}
	}

	public virtual void a(j5 A_0)
	{
		if (this.m_k != null)
		{
			this.m_k(A_0);
		}
	}

	public virtual void a(Constants.Log A_0, string A_1)
	{
		if (this.m_l != null)
		{
			if (this.m_b != null && this.m_b.Count > 0)
			{
				lock (this.m_b.SyncRoot)
				{
					foreach (DictionaryEntry item in this.m_b)
					{
						this.m_l((Constants.Log)item.Value, (string)item.Key);
					}
					this.m_b.Clear();
				}
			}
			this.m_l(A_0, A_1);
		}
		else
		{
			if (this.m_b == null)
			{
				this.m_b = new ListDictionary();
			}
			if (!this.m_b.Contains(A_1))
			{
				this.m_b.Add(A_1, A_0);
			}
		}
	}

	internal virtual void b(b A_0)
	{
		if (this.m_m != null)
		{
			this.m_m(a(A_0));
		}
	}

	internal virtual void b(uint A_0, ushort A_1)
	{
		if (this.m_o != null)
		{
			this.m_o(A_0, A_1);
		}
	}

	internal virtual void a(int A_0, string A_1)
	{
		if (this.m_p != null)
		{
			this.m_p(A_0, A_1);
		}
	}

	internal virtual void a(int A_0, int A_1)
	{
		if (this.m_q != null)
		{
			this.m_q(A_0, A_1);
		}
	}

	internal virtual void a(d0 A_0, string A_1)
	{
		if (this.m_r != null)
		{
			this.m_r(a(A_0), A_1);
		}
	}

	private int a(byte[] A_0, byte[] A_1)
	{
		for (int num = 0; num < A_0.Length; num++)
		{
			if (A_0[num] < A_1[num])
			{
				return -1;
			}
			if (A_0[num] > A_1[num])
			{
				return 1;
			}
		}
		return 0;
	}

	public bool d(string A_0)
	{
		MD5 mD = MD5.Create();
		byte[] array = null;
		string text = A_0;
		array = new byte[text.Length];
		for (int num = 0; num < text.Length; num++)
		{
			array[num] = Convert.ToByte(text[num]);
		}
		byte[] a_ = mD.ComputeHash(array);
		A_0 = l7.a(a_);
		if (A_0 == l7.c.b("RemotePassword"))
		{
			this.a = true;
			return true;
		}
		return false;
	}

	internal void b(e7 A_0)
	{
		if (this.a && A_0 != null)
		{
			h(A_0);
		}
	}

	internal void g(e7 A_0)
	{
		if (this.a && A_0 != null)
		{
			d(A_0);
		}
	}

	internal void e(e7 A_0)
	{
		if (this.a && A_0 != null)
		{
			a(A_0);
		}
	}

	internal void c(e7 A_0)
	{
		if (this.a && A_0 != null)
		{
			f(A_0);
		}
	}

	public void b(Constants.Log A_0, string A_1)
	{
		if (this.a)
		{
			a(A_0, A_1);
		}
	}

	internal void b(j5 A_0, byte[] A_1)
	{
		if (this.a && A_0 != null)
		{
			a(A_0, A_1);
		}
	}

	internal void b(j5 A_0)
	{
		if (this.a && A_0 != null)
		{
			a(A_0);
		}
	}

	internal void b(ArrayList A_0, int A_1)
	{
		if (!this.a || A_0 == null)
		{
			return;
		}
		ArrayList arrayList = new ArrayList(A_0.Count);
		foreach (jw item in A_0)
		{
			arrayList.Add(a(item));
		}
		a(arrayList, A_1);
	}

	internal void d(jq A_0, int A_1)
	{
		if (this.a && A_0 != null)
		{
			e(A_0, A_1);
		}
	}

	internal void d(int A_0)
	{
		if (this.a)
		{
			e(A_0);
		}
	}

	internal void b(jq A_0, int A_1)
	{
		if (this.a && A_0 != null)
		{
			c(A_0, A_1);
		}
	}

	public e7 j(byte[] A_0)
	{
		if (this.a)
		{
			f4 a_ = l7.h.j(A_0);
			return a(a_);
		}
		return null;
	}

	public e7 i(byte[] A_0)
	{
		if (this.a)
		{
			f4 a_ = l7.h.n(A_0);
			return a(a_);
		}
		return null;
	}

	private l3 a(b0 A_0)
	{
		l3 l10 = new l3();
		l10.a = A_0.a;
		l10.b = A_0.c;
		l10.c = A_0.b;
		return l10;
	}

	public l3[] r(byte[] A_0)
	{
		f4 f10 = l7.h.n(A_0);
		if (f10 == null)
		{
			return null;
		}
		l3 l10 = null;
		int num = 0;
		if (f10.a != null && f10.a.ay() != null && (f10.a.ay().Length > 0 || f10.a.au() > 0))
		{
			l10 = new l3();
			l10.a = l7.c.b("UserName");
			l10.c = f10.a.au();
			l10.b = f10.a.ay();
			num = 1;
		}
		if (f10.c != null && f10.c.Count > 0)
		{
			num += f10.c.Count;
		}
		if (num == 0)
		{
			return null;
		}
		l3[] array = new l3[num];
		int num2 = 0;
		if (l10 != null)
		{
			array[0] = l10;
			num2++;
		}
		if (f10.c != null && f10.c.Count > 0)
		{
			foreach (b0 item in f10.c)
			{
				array[num2] = a(item);
				num2++;
			}
		}
		return array;
	}

	internal e7 a(f4 A_0)
	{
		if (this.a)
		{
			if (A_0 == null)
			{
				return null;
			}
			e7 e10 = new e7();
			try
			{
				e10.a = A_0.a.at();
				e10.b = A_0.a.a5();
				e10.j = A_0.a.x();
				e10.k = A_0.a.az();
				e10.n = A_0.a.@as();
				e10.l = (byte)A_0.a.av();
				e10.m = (byte)A_0.a.m();
				e10.o = A_0.a.r();
				e10.i = A_0.a.p();
				e10.h = A_0.a.a6();
				e10.r = A_0.a.y();
				e10.s = A_0.a.q();
				e10.q = A_0.d.u();
				e10.z = A_0.a.ar();
				e10.x = A_0.a.s();
				if (e10.o.Length == 0)
				{
					e10.o = new byte[h1.e(A_0.a.x())];
					for (int num = 0; num < e10.o.Length; num++)
					{
						e10.o[num] = 0;
					}
				}
				e10.w = A_0.a.aa();
				if (A_0.b != null)
				{
					e10.d = (ushort)A_0.b.i();
					e10.g = A_0.b.g();
					e10.p = A_0.b.l();
					e10.e = A_0.b.b();
					e10.f = A_0.b.k();
				}
				else
				{
					e10.g = 0f;
					e10.d = 0;
				}
				e10.c = A_0.a.aj();
				e10.ad = A_0.d.s();
				e10.ae = A_0.d.o();
				e10.ai = (int)A_0.d.b();
				e10.y = false;
				if (A_0.a.s())
				{
					e10.c = A_0.a.w();
					e10.af = A_0.e.i().p();
					e10.ag = A_0.e.i().t();
					e10.ah = A_0.e.i().c();
					e10.y = A_0.a.n().s();
					if (A_0.e.k() != null)
					{
						e10.d += (ushort)A_0.e.k().g();
						e10.p = A_0.e.k().a();
						e10.f += A_0.e.k().f();
						e10.e += A_0.e.k().j();
						e10.ak = A_0.e.k().c();
					}
					else if (A_0.a.ag())
					{
						e10.p = null;
					}
					e10.g += A_0.e.j();
				}
				if (e10.j != 0)
				{
					e10.t = (decimal)(e10.j - e10.n) / (decimal)e10.j;
				}
				else
				{
					e10.t = 0m;
				}
				e10.u = A_0.a.t();
				if (A_0.a.av() != ee.i.e)
				{
					e10.v = l7.aa.b(A_0.a.t());
				}
				else
				{
					e10.v = "";
				}
				e10.aj = A_0.a.ay();
				if (A_0.c != null)
				{
					e10.aa = A_0.c.c();
					e10.ab = A_0.c.b;
				}
				else
				{
					e10.aa = false;
					e10.ab = false;
				}
				if (A_0.a.s() && A_0.e != null && A_0.e.e() != null && A_0.e.e().e() == DateTime.MaxValue && (A_0.a.m() == ee.i.a || A_0.a.m() == ee.i.e))
				{
					e10.ac = true;
				}
				else
				{
					e10.ac = false;
				}
				return e10;
			}
			catch
			{
				return e10;
			}
		}
		return null;
	}

	public e7[] r()
	{
		if (this.a)
		{
			e7[] array = new e7[l7.h.h()];
			int num = 0;
			l7.h.g();
			try
			{
				foreach (f4 item in l7.h.e())
				{
					if (!item.a.a1())
					{
						array[num] = new e7();
						array[num] = a(item);
						num++;
					}
				}
			}
			catch
			{
			}
			finally
			{
				l7.h.t();
			}
			return array;
		}
		return null;
	}

	public kg[] n()
	{
		if (this.a)
		{
			kg[] array = new kg[l7.j.a.Count];
			for (int num = 0; num != l7.j.a.Count; num++)
			{
				ref kg reference = ref array[num];
				reference = (kg)l7.j.a[num];
			}
			return array;
		}
		return null;
	}

	public lt o(byte[] A_0)
	{
		lt lt2 = default(lt);
		if (this.a)
		{
			return l7.h.n(A_0)?.a.ab() ?? lt2;
		}
		return lt2;
	}

	public bn w(byte[] A_0)
	{
		bn bn2 = new bn();
		if (this.a)
		{
			f4 f10 = l7.h.n(A_0);
			if (f10 == null)
			{
				return bn2;
			}
			bn2.a = f10.d.b();
			bn2.e = f10.d.p();
			bn2.g = f10.d.a();
			bn2.h = f10.d.l();
			bn2.f = f10.d.t();
			bn2.b = f10.d.k();
			bn2.c = f10.d.d();
			bn2.d = f10.d.i();
			bn2.j = f10.d.c();
			bn2.i = f10.d.g();
			bn2.k = f10.d.r();
		}
		return bn2;
	}

	public void c(byte[] A_0, bool A_1)
	{
		if (this.a)
		{
			f4 f10 = l7.h.n(A_0);
			if (f10 != null && f10.a.s())
			{
				f10.e.i().b(A_1);
			}
		}
	}

	public void a(byte[] A_0, bool A_1)
	{
		if (this.a)
		{
			f4 f10 = l7.h.n(A_0);
			if (f10 != null && f10.a.s())
			{
				f10.e.i().a(A_1);
			}
		}
	}

	public void m(byte[] A_0)
	{
		if (this.a)
		{
			l7.h.b(A_0);
		}
	}

	public void n(byte[] A_0)
	{
		if (this.a)
		{
			l7.h.h(A_0);
		}
	}

	public ao d(byte[] A_0)
	{
		if (!this.a)
		{
			return null;
		}
		f4 f10 = l7.h.n(A_0);
		if (f10 == null || f10.a == null || f10.e == null || f10.e.i() == null || !f10.a.s())
		{
			return null;
		}
		ao ao2 = new ao();
		ao2.a = f10.e.i().d();
		ao2.b = (string[])f10.e.i().r().ToArray(typeof(string));
		ao2.d = f10.e.i().ab();
		if (f10.e.e() != null)
		{
			ao2.i = f10.e.e().d();
			ao2.f = f10.e.e().e();
		}
		else
		{
			ao2.f = DateTime.MinValue;
			ao2.i = "";
		}
		if (f10.e.i().ae())
		{
			ao2.e = "PRIVATE TORRENT ";
		}
		else
		{
			ao2.e = "";
		}
		ao2.e += f10.e.i().y();
		ao2.g = f10.e.i().u();
		if (f10.e.e() != null)
		{
			ao2.h = f10.e.e().h();
		}
		else
		{
			ao2.h = "Unkown";
		}
		ao2.c = f10.e.i().g();
		return ao2;
	}

	public void a(byte[] A_0, string A_1, uint A_2)
	{
		f4 f10 = l7.h.n(A_0);
		if (f10 != null && f10.a.s())
		{
			f10.e.i().a(A_1, A_2);
		}
	}

	public void a(byte[] A_0, string[] A_1)
	{
		if (this.a)
		{
			f4 f10 = l7.h.n(A_0);
			if (f10 != null && f10.e != null && f10.a.s())
			{
				ArrayList a_ = new ArrayList(A_1);
				f10.e.a(a_);
			}
		}
	}

	public void a(byte[] A_0, uint A_1)
	{
		if (this.a)
		{
			f4 f10 = l7.h.n(A_0);
			if (f10 != null && f10.e != null && f10.a.s())
			{
				f10.e.i().a(A_1);
				f10.a.a2();
			}
		}
	}

	public bool a(byte[] A_0, string[] A_1, string A_2)
	{
		if (!this.a)
		{
			return false;
		}
		f4 f10 = l7.h.n(A_0);
		if (f10 == null || f10.e == null || !f10.a.s())
		{
			return false;
		}
		return f10.e.i().a(A_1, A_2);
	}

	public e7[] b()
	{
		if (this.a)
		{
			e7[] array = new e7[l7.h.h()];
			int num = 0;
			l7.h.g();
			try
			{
				foreach (f4 item in l7.h.p())
				{
					if (!item.a.ah() && item.a.ar())
					{
						array[num] = new e7();
						array[num] = a(item);
						num++;
					}
				}
			}
			catch
			{
			}
			finally
			{
				l7.h.t();
			}
			return array;
		}
		return null;
	}

	public e7[] h()
	{
		if (this.a)
		{
			ArrayList arrayList = new ArrayList();
			l7.h.g();
			try
			{
				foreach (f4 item in l7.h.p())
				{
					if (item.a.s() && item.a.m() == ee.i.e)
					{
						e7 value = a(item);
						arrayList.Add(value);
					}
				}
			}
			catch
			{
			}
			finally
			{
				l7.h.t();
			}
			e7[] result = null;
			if (arrayList.Count > 0)
			{
				result = (e7[])arrayList.ToArray(typeof(e7));
			}
			return result;
		}
		return null;
	}

	public j5[] b(byte[] A_0)
	{
		if (this.a)
		{
			f4 f10 = l7.h.n(A_0);
			if (f10 == null)
			{
				return null;
			}
			int num = 0;
			if (f10.b != null)
			{
				num += f10.b.i();
			}
			if (f10.e != null && f10.e.k() != null)
			{
				num += f10.e.k().g();
			}
			if (num == 0)
			{
				return null;
			}
			j5[] array = new j5[num];
			int num2 = 0;
			if (f10.b != null && f10.b.i() > 0)
			{
				lock (f10.b.d())
				{
					IEnumerator enumerator = f10.b.a();
					try
					{
						while (enumerator.MoveNext())
						{
							d0 a_ = (d0)enumerator.Current;
							if (num2 < array.Length)
							{
								array[num2] = a(a_);
								num2++;
								continue;
							}
							break;
						}
					}
					finally
					{
						IDisposable disposable = enumerator as IDisposable;
						if (disposable != null)
						{
							disposable.Dispose();
						}
					}
				}
			}
			if (f10.e != null && f10.e.k() != null)
			{
				lock (f10.e.k().d())
				{
					IEnumerator enumerator2 = f10.e.k().i();
					try
					{
						while (enumerator2.MoveNext())
						{
							e0 a_2 = (e0)enumerator2.Current;
							if (num2 < array.Length)
							{
								array[num2] = a(a_2);
								num2++;
								continue;
							}
							break;
						}
					}
					finally
					{
						IDisposable disposable2 = enumerator2 as IDisposable;
						if (disposable2 != null)
						{
							disposable2.Dispose();
						}
					}
				}
			}
			return array;
		}
		return null;
	}

	public j5[] s(byte[] A_0)
	{
		if (this.a)
		{
			ArrayList arrayList = new ArrayList();
			lock (l7.l.g().SyncRoot)
			{
				foreach (d0 item in l7.l.g())
				{
					if (A_0 == null || l7.a(A_0, item.r().a.w()))
					{
						arrayList.Add(a(item));
					}
				}
			}
			j5[] array = new j5[arrayList.Count];
			for (int num = 0; num < arrayList.Count; num++)
			{
				array[num] = (j5)arrayList[num];
			}
			return array;
		}
		return null;
	}

	public j5[] q()
	{
		if (this.a)
		{
			j5[] array = new j5[l7.l.a.Count + l7.ah.a.l().Count];
			int num = 0;
			foreach (d0 item in l7.l.a)
			{
				array[num] = a(item);
				num++;
			}
			lock (l7.ah.a.l().SyncRoot)
			{
				foreach (e0 item2 in l7.ah.a.l())
				{
					array[num] = a(item2);
					num++;
				}
				return array;
			}
		}
		return null;
	}

	public fs[] v(byte[] A_0)
	{
		if (!this.a)
		{
			return null;
		}
		Hashtable hashtable = new Hashtable();
		f4 f10 = l7.h.n(A_0);
		if (f10 == null || f10.b == null || f10.b.i() == 0)
		{
			return null;
		}
		ushort num = 0;
		lock (f10.b.d())
		{
			IEnumerator enumerator = f10.b.a();
			try
			{
				while (enumerator.MoveNext())
				{
					d0 d10 = (d0)enumerator.Current;
					if (d10.ax().Length > 0)
					{
						if (hashtable.ContainsKey(d10.ax()))
						{
							num = (ushort)hashtable[d10.ax()];
							hashtable[d10.ax()] = ++num;
						}
						else
						{
							hashtable[d10.ax()] = (ushort)1;
						}
					}
				}
			}
			finally
			{
				IDisposable disposable = enumerator as IDisposable;
				if (disposable != null)
				{
					disposable.Dispose();
				}
			}
		}
		fs[] array = new fs[hashtable.Count];
		num = 0;
		foreach (string key in hashtable.Keys)
		{
			array[num] = new fs();
			array[num].a = key;
			array[num].b = (ushort)hashtable[key];
			num++;
		}
		return array;
	}

	internal i7 a(b A_0)
	{
		i7 i8 = new i7();
		i8.a = A_0.l();
		i8.b = new IPAddress(A_0.q()).ToString();
		i8.c = A_0.q();
		i8.h = A_0.al();
		i8.j = A_0.p();
		i8.d = A_0.a();
		i8.e = new DateTime(A_0.r());
		i8.g = A_0.j();
		i8.f = (byte)A_0.ah();
		i8.i = A_0.af();
		return i8;
	}

	public i7 b(uint A_0)
	{
		b b10 = l7.g.d(A_0, 0);
		if (b10 == null)
		{
			return null;
		}
		return a(b10);
	}

	public i7[] m()
	{
		if (this.a)
		{
			i7[] array = new i7[l7.g.Count];
			int num = 0;
			{
				foreach (b item in l7.g)
				{
					array[num] = a(item);
					num++;
				}
				return array;
			}
		}
		return null;
	}

	internal j5 a(e0 A_0)
	{
		if (this.a)
		{
			j5 j10 = new j5();
			j10.a = A_0.ag();
			j10.b = A_0.ak();
			j10.c = A_0.ak();
			j10.d = A_0.w();
			j10.e = A_0.ad();
			j10.f = 0u;
			j10.g = A_0.al();
			j10.i = 0u;
			j10.m = A_0.ac();
			j10.n = 0;
			j10.j = 0u;
			j10.k = A_0.ai();
			j10.l = A_0.s();
			j10.q = (float)Math.Round(A_0.p() / 1024f, 1);
			j10.r = A_0.i();
			if (A_0.ah() != null)
			{
				j10.u = A_0.ah();
			}
			else
			{
				j10.u = null;
			}
			j10.v = j10.u;
			j10.w = A_0.ab();
			j10.y = true;
			return j10;
		}
		return null;
	}

	internal j5 a(d0 A_0)
	{
		if (this.a)
		{
			j5 j10 = new j5();
			j10.a = A_0.bd();
			j10.b = A_0.ax();
			if (A_0.r() != null && A_0.r().a != null)
			{
				j10.c = A_0.r().a.at();
			}
			else
			{
				j10.c = "";
			}
			j10.d = A_0.x();
			j10.e = A_0.v();
			j10.f = A_0.ap();
			j10.g = A_0.bb();
			j10.h = A_0.y();
			if (A_0.y() == "Plus" && A_0.bb() == "Lphant")
			{
				j10.g = "Lphant Plus";
			}
			j10.i = A_0.a5();
			j10.z = A_0.a8();
			j10.m = (byte)A_0.p();
			if (j10.m == 1 && A_0.t())
			{
				j10.m += 100;
			}
			j10.n = (byte)A_0.ag();
			if (j10.n == 4 && A_0.av())
			{
				j10.n += 100;
			}
			j10.j = A_0.br();
			j10.k = A_0.at();
			j10.l = A_0.bm();
			j10.o = A_0.bj();
			j10.p = A_0.bx();
			j10.q = (float)Math.Round(A_0.bu() / 1024f, 1);
			j10.r = A_0.a1();
			j10.s = A_0.bk();
			if (A_0.bl() == 0)
			{
				j10.t = j10.s;
			}
			else
			{
				j10.t = A_0.bl();
			}
			if (A_0.ai() != null)
			{
				BitArray bitArray = new BitArray(A_0.ai().Length, defaultValue: false);
				for (int num = 0; num < A_0.ai().Length; num++)
				{
					if (A_0.ai()[num] == 3)
					{
						bitArray[num] = true;
					}
				}
				j10.u = bitArray;
			}
			else
			{
				j10.u = null;
			}
			if (j10.u != null)
			{
				j10.aa = A_0.be();
			}
			if (A_0.au() != null)
			{
				BitArray bitArray2 = new BitArray(A_0.au().Length, defaultValue: false);
				for (int num2 = 0; num2 < A_0.au().Length; num2++)
				{
					if (A_0.au()[num2] == 3)
					{
						bitArray2[num2] = true;
					}
				}
				j10.v = bitArray2;
			}
			else
			{
				j10.v = null;
			}
			j10.w = A_0.bh();
			if (A_0.a0())
			{
				j10.x = A_0.aw();
				if (j10.x.Length == 0)
				{
					j10.x = "not configured";
				}
			}
			j10.y = false;
			return j10;
		}
		return null;
	}

	public j5 c(uint A_0, ushort A_1, uint A_2, byte[] A_3)
	{
		if (this.a)
		{
			d0 d10 = l7.i.a(A_0, A_1, A_2, A_3);
			if (d10 != null)
			{
				j5 j10 = new j5();
				return a(d10);
			}
			return null;
		}
		return null;
	}

	public j5 b(uint A_0, ushort A_1, uint A_2, byte[] A_3)
	{
		if (this.a)
		{
			d0 d10 = l7.l.a(A_0, A_1, A_2, A_3);
			if (d10 != null)
			{
				j5 j10 = new j5();
				return a(d10);
			}
			e0 e10 = l7.ah.a.a(A_0, A_1, A_3);
			if (e10 != null)
			{
				j5 j11 = new j5();
				return a(e10);
			}
			return null;
		}
		return null;
	}

	public j5 a(uint A_0, ushort A_1, uint A_2, byte[] A_3, byte[] A_4)
	{
		if (this.a)
		{
			f4 f10 = l7.h.j(A_4);
			if (f10 == null)
			{
				return null;
			}
			d0 d10 = null;
			if (f10.b != null)
			{
				d10 = f10.b.a(A_0, A_1, A_2, A_3);
				if (d10 != null)
				{
					return a(d10);
				}
			}
			if (d10 == null && f10.e != null && f10.e.k() != null)
			{
				e0 e10 = f10.e.k().a(A_0, A_1, A_3);
				if (e10 != null)
				{
					return a(e10);
				}
			}
			return null;
		}
		return null;
	}

	public void a(uint A_0, ushort A_1, uint A_2, byte[] A_3)
	{
		if (this.a)
		{
			l7.i.a(A_0, A_1, A_2, A_3)?.ba();
		}
	}

	public void a(uint A_0, ushort A_1, uint A_2, byte[] A_3, string A_4)
	{
		if (this.a)
		{
			l7.i.a(A_0, A_1, A_2, A_3)?.b(A_4);
		}
	}

	public void a(uint A_0, ushort A_1, uint A_2, byte[] A_3, ushort A_4, string A_5, string A_6, string A_7, uint A_8, bool A_9)
	{
		if (this.a)
		{
			l7.j.a(A_0, A_1, A_2, A_3, A_4, A_5, A_6, A_7, A_8);
		}
	}

	public void a(uint A_0, byte[] A_1, ushort A_2, bool A_3)
	{
		if (this.a)
		{
			l7.j.a(A_0, A_1, A_2, A_3);
		}
	}

	public void a(byte[] A_0, uint A_1, ushort A_2)
	{
		if (this.a)
		{
			l7.j.a(A_0, A_1, A_2);
		}
	}

	public void u(byte[] A_0)
	{
		if (this.a)
		{
			l7.h.p(A_0);
		}
	}

	public bs p()
	{
		if (this.a)
		{
			bs bs2 = new bs();
			if (l7.g.h() != null)
			{
				bs2.a = l7.g.h().l();
				bs2.ae = l7.g.h().u();
				bs2.f = l7.g.h().al();
				bs2.g = l7.g.h().j();
				bs2.ac = l7.g.h().q();
				bs2.ad = l7.g.h().a();
			}
			else
			{
				bs2.a = l7.d.c("SRV_DISCONNECTED");
				bs2.f = 0u;
				bs2.g = 0u;
				bs2.ac = 0u;
				bs2.ad = 0;
			}
			if (l7.g.h() != null)
			{
				bs2.d = l7.g.h().aa();
				bs2.e = l7.g.h().ak();
			}
			else
			{
				bs2.d = 0u;
			}
			bs2.b = (ushort)l7.f.f();
			bs2.c = (ushort)l7.f.b();
			bs2.h = l7.h.k();
			bs2.i = l7.h.r();
			bs2.j = l7.h.l();
			bs2.k = l7.l.i() + l7.ah.a();
			bs2.l = l7.l.i();
			bs2.m = l7.ah.a();
			bs2.o = (float)Math.Round(l7.q.f(), 1);
			bs2.n = (float)Math.Round(l7.q.e(), 1);
			bs2.q = (float)Math.Round(l7.q.h(), 1);
			bs2.p = (float)Math.Round(l7.q.i(), 1);
			bs2.s = (float)Math.Round(l7.q.j(), 1);
			bs2.r = (float)Math.Round(l7.q.d(), 1);
			bs2.w = l7.q.g();
			bs2.z = l7.q.b();
			bs2.y = l7.q.k();
			bs2.x = l7.q.m();
			bs2.t = l7.q.a();
			bs2.u = l7.q.l();
			bs2.v = l7.q.c();
			bs2.aa = l7.h.s();
			bs2.ab = l7.h.j();
			bs2.af = global::f.a().f();
			bs2.ag = global::f.a().q();
			if (bs2.af)
			{
				bs2.ah = global::f.a().d();
				global::f.a().a(out bs2.ai, out bs2.aj);
				bs2.ak = (byte)global::f.a().v.c();
			}
			return bs2;
		}
		return null;
	}

	public void a()
	{
		if (this.a)
		{
			l7.g.e();
		}
	}

	public bool c(uint A_0, ushort A_1)
	{
		if (this.a)
		{
			return l7.g.e(A_0, A_1);
		}
		return false;
	}

	public bool a(uint A_0, ushort A_1)
	{
		if (this.a)
		{
			return l7.g.a(A_0, A_1);
		}
		return false;
	}

	public void a(uint A_0, ushort A_1, Constants.ServerPriority A_2)
	{
		if (this.a)
		{
			l7.g.a(A_0, A_1, A_2);
		}
	}

	public void a(jq A_0, int A_1)
	{
		if (!this.a)
		{
			return;
		}
		a("ed2k://|file|" + A_0.a + "|" + A_0.c + "|" + A_0.b + "|/", A_1: false);
		if (l7.m.Count == 0 || l7.m[A_1] == null)
		{
			foreach (d9 value in l7.m.Values)
			{
				foreach (jw value2 in ((Hashtable)value.Clone()).Values)
				{
					if (value2.a == A_0.b)
					{
						value2.b();
					}
				}
			}
			return;
		}
		d9 d11 = (d9)l7.m[A_1];
		foreach (jw value3 in ((Hashtable)d11.Clone()).Values)
		{
			if (value3.a == A_0.b)
			{
				if (value3.l == Constants.SearchResultState.New)
				{
					value3.l = Constants.SearchResultState.AlreadyDownloading;
				}
				value3.b();
				l7.b(value3, A_1);
			}
		}
	}

	public bool b(string A_0, string A_1)
	{
		if (!this.a)
		{
			return false;
		}
		mi mi2 = new mi(A_0);
		bool flag;
		if (mi2.a())
		{
			byte[] a_ = ((A_1.Length <= 0) ? null : l7.b(A_1));
			flag = l7.h.a(mi2.e(), mi2.d(), mi2.b(), mi2.g(), a_);
		}
		else
		{
			flag = false;
		}
		if (!flag)
		{
			i2.a(Constants.Log.Notify, "This elink can not be attached to the file");
		}
		return flag;
	}

	public void h(byte[] A_0)
	{
		if (this.a)
		{
			l7.h.d(A_0);
		}
	}

	public string b(byte[] A_0, bool A_1)
	{
		if (!this.a)
		{
			return "";
		}
		f4 f10 = l7.h.n(A_0);
		if (f10 == null || !f10.a.ar())
		{
			return "";
		}
		string text = "ed2k://|file|" + f10.a.at() + "|" + f10.a.x() + "|" + l7.a(f10.a.aj()) + "|/";
		if (A_1 && l7.g.h() != null && l7.g.h().aa() > 16777216)
		{
			string text2 = text;
			return text2 + "|sources," + f() + ":" + l7.c.b("TCPPort") + "|/";
		}
		return text;
	}

	public mu b(string A_0)
	{
		if (!this.a)
		{
			return null;
		}
		mu mu2 = new mu();
		if (mu2.f(A_0))
		{
			return mu2;
		}
		return null;
	}

	public void a(mu A_0, bool A_1)
	{
		l7.h.a(A_0, A_1);
	}

	public void a(string A_0, bool A_1)
	{
		if (!this.a)
		{
			return;
		}
		mi mi2 = new mi(A_0);
		if (mi2.a())
		{
			if (!dl.a(mi2.e(), mi2.b(), "") && l7.h.a(mi2.e(), mi2.d(), mi2.b(), mi2.g()) && A_1)
			{
				l7.h.o(mi2.b());
			}
			return;
		}
		if (mi2.h())
		{
			l7.g.a(mi2.c(), mi2.f());
			return;
		}
		mu mu2 = new mu();
		if (mu2.f(A_0))
		{
			l7.h.a(mu2, A_1);
		}
		else
		{
			i2.a(Constants.Log.Notify, "LNK_INVALID", A_0);
		}
	}

	public void c(string A_0)
	{
		if (this.a)
		{
			l7.c(A_0);
		}
	}

	[SpecialName]
	public string c()
	{
		return l7.e();
	}

	public void t()
	{
		l7.f();
	}

	public void g()
	{
		if (this.a)
		{
			l7.b();
		}
	}

	public void a(int A_0, string A_1, bool A_2, string A_3, ulong A_4, ulong A_5, uint A_6, string A_7, string A_8)
	{
		if (this.a)
		{
			l7.a(A_0, A_1, A_2, A_3, A_4, A_5, A_6, A_7, A_8);
		}
	}

	public void f(int A_0)
	{
		if (this.a)
		{
			l7.c(A_0);
		}
	}

	internal jq a(jw A_0)
	{
		if (this.a)
		{
			jq jq2 = new jq();
			jq2 = new jq();
			jq2.a = A_0.b;
			jq2.c = A_0.c;
			jq2.b = A_0.a;
			jq2.d = A_0.d;
			jq2.h = A_0.l;
			jq2.e = A_0.e;
			jq2.g = A_0.g;
			jq2.f = A_0.f;
			jq2.i = A_0.h;
			jq2.j = A_0.i;
			jq2.k = A_0.k;
			if (A_0.m != null && A_0.m.Count > 1)
			{
				jq2.l = new ArrayList(A_0.m);
			}
			return jq2;
		}
		return null;
	}

	public void b(int A_0)
	{
		if (this.a)
		{
			if (A_0 < 0)
			{
				A_0 = l7.m.Count - 1;
			}
			if (l7.m.Count != 0 && l7.m[A_0] != null)
			{
				((d9)l7.m[A_0])?.a();
			}
		}
	}

	public void c(int A_0)
	{
		if (this.a)
		{
			l7.b(A_0);
		}
	}

	public jq[] a(int A_0)
	{
		if (this.a)
		{
			if (A_0 < 0)
			{
				A_0 = l7.m.Count - 1;
			}
			if (l7.m.Count == 0 || l7.m.Count <= A_0)
			{
				return null;
			}
			d9 d10 = (d9)l7.m[A_0];
			jq[] array = new jq[d10.Count];
			int num = 0;
			lock (l7.m[A_0])
			{
				foreach (jw value in d10.Values)
				{
					array[num] = a(value);
					num++;
				}
				return array;
			}
		}
		return null;
	}

	public h0 k()
	{
		h0 h10 = new h0();
		h10.k = l7.c.c("AutoExtendSearch");
		h10.e = l7.c.c("AutoReconnect");
		h10.f = l7.c.c("AutoReconnectKad");
		h10.m = l7.c.c("ICHEnabled");
		h10.i = l7.c.h("MaxConnections");
		h10.h = l7.c.n("MaxDownloadRate");
		h10.d = l7.c.g("MaxServerFails");
		h10.j = l7.c.h("MaxSourcesPerFile");
		h10.g = l7.c.n("MaxUploadRate");
		h10.l = l7.c.h("QueueLength");
		h10.v = l7.c.f("SharedFolders");
		h10.w = l7.c.f("TempFolders");
		h10.b = l7.c.t("UDPPort");
		h10.a = l7.c.t("TCPPort");
		h10.c = l7.c.c("UseEmuleProtocol");
		h10.s = l7.c.b("UserName");
		h10.t = l7.g();
		h10.n = l7.c.c("RemoteControlEnabled");
		h10.o = l7.c.c("DownloadServerMet");
		h10.p = l7.c.b("ServerMetUri");
		h10.q = l7.c.b("Language");
		h10.r = (Constants.AllowViewShared)(object)l7.c.a("AllowViewShared", Constants.AllowViewShared.Nobody);
		h10.x = l7.c.h("RemoteControlPort");
		h10.y = "*****";
		h10.z = l7.c.c("OSigEnabled");
		h10.aa = l7.c.c("IPFilterEnabled");
		h10.ad = l7.c.c("StartNextStoppedFile");
		h10.ae = l7.c.c("WebCacheEnabled");
		h10.af = l7.c.b("WebCacheProxy");
		h10.ag = l7.c.t("WebCacheProxyPort");
		h10.ah = l7.c.c("WebInterfaceEnabled");
		h10.ai = l7.c.c("WebInterfaceUseNew");
		h10.aj = l7.c.c("TelnetInterfaceEnabled");
		h10.ak = l7.c.t("TelnetInterfacePort");
		h10.ao = l7.c.n("BTUpSpeedBalance");
		h10.ap = l7.c.h("BTMaxConnectionsTotal");
		h10.aq = l7.c.h("BTMaxConnectionsPerFile");
		h10.ar = l7.c.c("BTFixedSpeedBalance");
		h10.al = l7.c.c("ReceiveMessageFromFriendOnly");
		h10.am = l7.c.c("UseSyncSockets");
		h10.@as = l7.c.c("UpdateServerListFromServer");
		if (h10.t > 16777216)
		{
			h10.u = true;
		}
		else
		{
			h10.u = false;
		}
		h10.ac = l7.c.f("AllowedIP");
		h10.ab = (CompressionType)(object)l7.c.a("CompressionMethod", CompressionType.Zip);
		h10.an = l7.c.f("MessageFilter");
		h10.au = l7.c.c("BTAutoaddTorrents");
		h10.at = l7.c.c("BTAutostartTorrents");
		h10.av = l7.c.c("BTCopyToIncoming");
		h10.aw = l7.c.i("BTSeedRatio");
		h10.ax = l7.c.i("BTSeedTime");
		h10.ay = l7.c.c("ClientObfuscationEnabled");
		h10.az = l7.c.c("ClientObfuscationRequested");
		h10.a0 = l7.c.c("ServerObfuscationEnabled");
		h10.a1 = l7.c.t("WebInterfacePort");
		h10.a2 = l7.c.i("SocketsMode");
		h10.a3 = l7.c.c("UPNPEnabled");
		return h10;
	}

	public void a(h0 A_0)
	{
		l7.c.b("AutoExtendSearch", A_0.k);
		l7.c.b("AutoReconnect", A_0.e);
		l7.c.b("AutoReconnectKad", A_0.f);
		l7.c.b("ICHEnabled", A_0.m);
		l7.c.b("MaxConnections", A_0.i);
		l7.c.b("MaxServerFails", A_0.d);
		l7.c.b("MaxSourcesPerFile", A_0.j);
		l7.c.b("MaxUploadRate", A_0.g);
		l7.c.b("MaxDownloadRate", A_0.h);
		ArrayList arrayList = new ArrayList(A_0.v);
		ArrayList arrayList2 = new ArrayList();
		int num = 0;
		foreach (string item in arrayList)
		{
			if (num > 0)
			{
				string path = item;
				if (item.Length > 0 && item[0] == '+')
				{
					path = item.Substring(1);
				}
				if (Directory.Exists(path))
				{
					arrayList2.Add(item);
				}
			}
			else
			{
				arrayList2.Add(item);
			}
			num++;
		}
		l7.c.b("SharedFolders", arrayList2.ToArray(typeof(string)) as string[]);
		arrayList = new ArrayList(A_0.w);
		arrayList2 = new ArrayList();
		foreach (string item2 in arrayList)
		{
			if (item2.Length != 0)
			{
				string path2 = item2;
				if (item2[0] == '+')
				{
					path2 = item2.Substring(1);
				}
				if (Directory.Exists(path2))
				{
					arrayList2.Add(item2);
				}
			}
		}
		if (arrayList2.Count > 0)
		{
			l7.c.b("TempFolders", arrayList2.ToArray(typeof(string)) as string[]);
		}
		else
		{
			l7.c.b("TempFolders", null);
			string[] array = l7.c.f("TempFolders");
			l7.c.b("TempFolders", array);
			i2.a(Constants.Log.Notify, "No valid temp folders found, the default temp was configured: " + array[0]);
		}
		l7.c.b("UDPPort", A_0.b);
		l7.c.b("TCPPort", A_0.a);
		l7.c.b("UseEmuleProtocol", A_0.c);
		l7.c.b("UserName", (A_0.s.Length == 0) ? "http://www.lphant.com" : A_0.s);
		l7.c.b("RemoteControlEnabled", A_0.n);
		l7.c.b("DownloadServerMet", A_0.o);
		l7.c.b("ServerMetUri", A_0.p);
		l7.c.b("Language", A_0.q);
		l7.c.b("AllowViewShared", A_0.r);
		l7.c.b("UseEmuleProtocol", true);
		l7.c.b("AutoExtendSearch", true);
		l7.c.b("RemoteControlPort", A_0.x);
		if (A_0.y != "*****")
		{
			l7.c.b("RemotePassword", A_0.y);
		}
		l7.c.b("OSigEnabled", A_0.z);
		l7.c.b("IPFilterEnabled", A_0.aa);
		l7.c.b("UpdateServerListFromServer", A_0.@as);
		l7.c.b("CompressionMethod", A_0.ab);
		l7.c.b("AllowedIP", A_0.ac);
		l7.c.b("StartNextStoppedFile", A_0.ad);
		l7.c.b("WebCacheEnabled", A_0.ae);
		l7.c.b("WebCacheProxy", A_0.af);
		l7.c.b("WebCacheProxyPort", A_0.ag);
		l7.c.b("WebInterfaceEnabled", A_0.ah);
		l7.c.b("WebInterfaceUseNew", A_0.ai);
		l7.c.b("QueueLength", A_0.l);
		l7.c.b("TelnetInterfaceEnabled", A_0.aj);
		l7.c.b("TelnetInterfacePort", A_0.ak);
		l7.c.b("BTUpSpeedBalance", A_0.ao);
		l7.c.b("BTMaxConnectionsTotal", A_0.ap);
		l7.c.b("BTMaxConnectionsPerFile", A_0.aq);
		l7.c.b("BTFixedSpeedBalance", A_0.ar);
		l7.c.b("ReceiveMessageFromFriendOnly", A_0.al);
		l7.c.b("UseSyncSockets", A_0.am);
		try
		{
			string[] array2 = l7.c.f("MessageFilter");
			string text3 = "";
			string[] array3 = array2;
			foreach (string text4 in array3)
			{
				text3 += text4;
			}
			string text5 = "";
			if (A_0.an == null)
			{
				A_0.an = new string[0];
			}
			string[] array4 = A_0.an;
			foreach (string text6 in array4)
			{
				text5 += text6;
			}
			l7.c.b("MessageFilter", A_0.an);
			if (text3 != text5)
			{
				foreach (f4 item3 in l7.h.e())
				{
					if (item3.c != null)
					{
						item3.c.b();
					}
				}
			}
		}
		catch
		{
		}
		l7.c.b("BTAutoaddTorrents", A_0.au);
		l7.c.b("BTAutostartTorrents", A_0.at);
		l7.c.b("BTCopyToIncoming", A_0.av);
		l7.c.b("BTSeedRatio", A_0.aw);
		l7.c.b("BTSeedTime", A_0.ax);
		l7.c.b("ClientObfuscationEnabled", A_0.ay);
		l7.c.b("ClientObfuscationRequested", A_0.az);
		l7.c.b("ServerObfuscationEnabled", A_0.a0);
		l7.c.b("WebInterfacePort", A_0.a1);
		l7.c.b("SocketsMode", A_0.a2);
		l7.c.b("UPNPEnabled", A_0.a3);
		l7.c.d();
	}

	public void e(byte[] A_0)
	{
		if (this.a)
		{
			l7.h.o(A_0);
		}
	}

	public void q(byte[] A_0)
	{
		if (this.a)
		{
			l7.h.l(A_0);
		}
	}

	public void a(byte[] A_0)
	{
		if (this.a)
		{
			l7.h.i(A_0);
		}
	}

	public void g(byte[] A_0)
	{
		if (this.a)
		{
			l7.h.k(A_0);
		}
	}

	public void f(byte[] A_0)
	{
		if (this.a)
		{
			l7.h.c(A_0);
		}
	}

	public void c(byte[] A_0)
	{
		if (this.a)
		{
			l7.h.g(A_0);
		}
	}

	public void p(byte[] A_0)
	{
		if (this.a)
		{
			l7.h.m(A_0);
		}
	}

	public void b(byte[] A_0, Constants.Priority A_1)
	{
		if (this.a)
		{
			l7.h.n(A_0)?.a.b(A_1);
		}
	}

	public void a(byte[] A_0, Constants.Priority A_1)
	{
		if (this.a)
		{
			l7.h.a(A_0, A_1);
		}
	}

	public void a(byte[] A_0, string A_1)
	{
		if (this.a)
		{
			f4 f10 = l7.h.n(A_0);
			if (f10 != null)
			{
				A_1 = ew.a(A_1);
				f10.a.d(A_1);
			}
		}
	}

	public void a(byte[] A_0, string A_1, byte A_2)
	{
		if (this.a)
		{
			f4 f10 = l7.h.n(A_0);
			if (f10 != null)
			{
				f10.a.c(A_1);
				f10.a.a(A_2);
			}
		}
	}

	public void a(byte[] A_0, ref string A_1, ref byte A_2)
	{
		if (this.a)
		{
			f4 f10 = l7.h.n(A_0);
			if (f10 != null)
			{
				A_1 = f10.a.ay();
				A_2 = f10.a.au();
			}
		}
	}

	public void u()
	{
		if (this.a)
		{
			l7.h.o();
		}
	}

	public int o()
	{
		if (this.a)
		{
			return l7.f.f();
		}
		return 0;
	}

	public j3[] s()
	{
		if (this.a)
		{
			lock (l7.aa.a.SyncRoot)
			{
				j3[] array = new j3[l7.aa.a.Count];
				for (int num = 0; num < l7.aa.a.Count; num++)
				{
					array[num] = a((f7)l7.aa.a[num]);
				}
				return array;
			}
		}
		return null;
	}

	public bool a(uint A_0, string A_1, string A_2, uint A_3, string A_4)
	{
		if (this.a)
		{
			bool result = l7.aa.a(A_0, A_1, A_2, A_3, A_4);
			l7.h.m();
			return result;
		}
		return false;
	}

	public void b(byte[] A_0, string A_1)
	{
		if (this.a)
		{
			l7.h.a(A_0, A_1);
		}
	}

	public void b(byte[] A_0, uint A_1)
	{
		if (this.a)
		{
			l7.h.n(A_0)?.a.a(A_1);
		}
	}

	public j3 a(string A_0)
	{
		if (this.a)
		{
			return a(l7.aa.a(A_0));
		}
		return null;
	}

	public bool a(uint A_0)
	{
		if (this.a)
		{
			l7.h.a(A_0);
			return l7.aa.a(A_0);
		}
		return false;
	}

	public j3 a(f7 A_0)
	{
		if (A_0 == null)
		{
			return null;
		}
		j3 j10 = new j3();
		j10.c = A_0.d();
		j10.a = A_0.a();
		j10.b = A_0.e();
		j10.d = A_0.b();
		j10.e = A_0.c();
		return j10;
	}

	public DateTime e()
	{
		return l7.q.n();
	}

	public string i()
	{
		try
		{
			IPHostEntry hostEntry = Dns.GetHostEntry(Dns.GetHostName());
			return hostEntry.AddressList[0].ToString();
		}
		catch
		{
			return "";
		}
	}

	public string f()
	{
		try
		{
			uint num = l7.g();
			if (num < 16777216)
			{
				return "";
			}
			IPAddress iPAddress = new IPAddress(num);
			return iPAddress.ToString();
		}
		catch
		{
			return "";
		}
	}

	public void a(Stream A_0, Stream A_1)
	{
		l7.x = new cg(this, A_0, A_1, A_3: true);
	}

	public object a(string A_0, string A_1, uint A_2, bool A_3, string A_4, string[] A_5, bool A_6, bool A_7)
	{
		mu mu2 = new mu();
		mu2.b(A_0, A_1, A_2, A_3, A_4, A_5, A_6, A_7);
		return mu2;
	}

	public void a(object A_0)
	{
		mu mu2 = (mu)A_0;
		mu2.o();
	}

	public string[] e(string A_0)
	{
		if (!this.a)
		{
			return new string[1] { "" };
		}
		mu mu2 = new mu();
		if (mu2.f(A_0))
		{
			if (mu2.m().Count == 0)
			{
				return new string[1] { mu2.j() };
			}
			return new ArrayList(mu2.m().Keys).ToArray(typeof(string)) as string[];
		}
		return new string[1] { "Error opening torrent" };
	}

	public void a(string A_0, string A_1)
	{
		if (this.a)
		{
			l8.b(A_0, A_1);
		}
	}

	public void d()
	{
		if (global::f.a().f() || global::f.a().c())
		{
			global::f.a().e();
		}
		else
		{
			global::f.a().m();
		}
	}

	public bool t(byte[] A_0)
	{
		if (global::f.a().f())
		{
			return global::f.a().c.c(A_0);
		}
		return false;
	}

	public void l(byte[] A_0)
	{
		if (global::f.a().f())
		{
			global::f.a().c.a(A_0, A_1: false);
		}
	}
}