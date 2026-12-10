using System;

namespace eLePhant.eDonkey;

public class CStatistics
{
	private ulong m_SessionDown;

	private ulong m_SessionDownWebCache;

	private ulong m_SessionUp;

	private DateTime m_StartTime;

	public DateTime KernelStartedTime => m_StartTime;

	public ulong GetSesionDown()
	{
		return m_SessionDown;
	}

	public ulong GetSesionDownWebCache()
	{
		return m_SessionDownWebCache;
	}

	public ulong GetSessionUp()
	{
		return m_SessionUp;
	}

	public float GetAvgDown()
	{
		TimeSpan timeSpan = DateTime.Now - m_StartTime;
		return (float)m_SessionDown / 1024f / ((float)timeSpan.TotalSeconds + 1f);
	}

	public float GetAvgUp()
	{
		TimeSpan timeSpan = DateTime.Now - m_StartTime;
		return (float)m_SessionUp / 1024f / ((float)timeSpan.TotalSeconds + 1f);
	}

	public CStatistics()
	{
		m_StartTime = DateTime.Now;
		m_SessionDown = 0uL;
		m_SessionDown = 0uL;
		m_SessionUp = 0uL;
		m_SessionDownWebCache = 0uL;
	}

	public void IncSessionDown(int nbytes)
	{
		m_SessionDown += (ulong)nbytes;
	}

	public void IncSessionDownWebCache(int nbytes)
	{
		m_SessionDown += (ulong)nbytes;
		m_SessionDownWebCache += (ulong)nbytes;
	}

	public void IncSessionUp(int nbytes)
	{
		m_SessionUp += (ulong)nbytes;
	}
}
